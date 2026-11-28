// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The program's window: what the web wrapper (plugin.ts, controller.ts) did in the browser.
//!
//! - the node's data comes from the host (`mircmd:gpu/node`) in the binary layouts of
//!   mircmd-chemistry-data; the changes other windows make are applied to the molecule, which keeps
//!   the selection, the cloaked atoms, the labels and the edited bonds;
//! - drag rotates the scene, the wheel scales it, the arrows and `=`/`-` do both while they are held;
//! - the atom under the cursor is found on the GPU (a picking pass, read back) and highlighted with
//!   a hint (its symbol and number); a click without a drag selects it;
//! - the control panel, the context menu and the dialogs, shown by the host with Qt, are described in
//!   panel.rs, menu.rs and dialogs.rs; their events are applied in actions.rs.

mod actions;
mod dialogs;
mod menu;
mod panel;

use std::cell::RefCell;

use serde_json::Value;

use crate::config::Config;
use crate::core::Vec3;
use crate::mircmd::gpu::{canvas, node, ui};
use crate::scene::{self, Scene};
use crate::shared_lib::types::{AtomicCoordinates, VolumeCube};
use crate::wgpu;

const ATOMIC_COORDINATES: &str = "mircmd:chemistry:atomic_coordinates";
const VOLUME_CUBE: &str = "mircmd:chemistry:volume_cube";

/// Degrees of rotation per logical pixel of a drag, and per frame of a held arrow key.
const ROTATION_SPEED: f32 = 0.5;
/// The change of the scale per notch of the wheel, and per frame of a held key.
const ZOOM_STEP: f32 = 0.05;

const KEY_LEFT: u32 = 0x0100_0012;
const KEY_UP: u32 = 0x0100_0013;
const KEY_RIGHT: u32 = 0x0100_0014;
const KEY_DOWN: u32 = 0x0100_0015;
const KEY_EQUAL: u32 = 0x3d;
const KEY_MINUS: u32 = 0x2d;
/// Qt's flag of the keys of a keypad: on macOS the arrows have it too.
const KEYPAD_MODIFIER: u32 = 0x2000_0000;
/// Asks for the next frame as soon as this one is shown.
const NEXT_FRAME: u32 = 1;

struct Visualizer {
    surface: wgpu::Surface,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    scene: Scene,
    settings: Config,
    node_type: String,
    version: u64,
    drag: Option<(f32, f32)>,
    dragged: bool,
    held_keys: Vec<u32>,
    panel: panel::State,
    dialog: dialogs::State,
}

thread_local! {
    static VISUALIZER: RefCell<Option<Visualizer>> = const { RefCell::new(None) };
}

pub async fn init() -> Result<(), String> {
    let node_type = node::node_type();
    if node_type != ATOMIC_COORDINATES && node_type != VOLUME_CUBE {
        return Err(format!("cannot show {node_type}"));
    }
    let (device, queue) = wgpu::request_device().await?;
    let (width, height) = canvas::dimensions();
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: wgpu::preferred_surface_format(),
        width: width.max(1),
        height: height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    let surface = wgpu::Surface;
    surface.configure(&device, &config);
    let mut scene = Scene::new(&device, &queue, &config);
    scene.projection_manager.set_viewport(config.width, config.height);
    let settings = Config::new();
    let panel = panel::State::new(&settings);
    let mut visualizer = Visualizer {
        surface,
        device,
        queue,
        config,
        scene,
        settings,
        node_type,
        version: node::version(),
        drag: None,
        dragged: false,
        held_keys: Vec::new(),
        panel,
        dialog: dialogs::State::default(),
    };
    visualizer.load()?;
    actions::adjust_axes_length(&mut visualizer);
    VISUALIZER.set(Some(visualizer));
    Ok(())
}

impl Visualizer {
    /// Builds the scene's objects from the node's data, at start.
    fn load(&mut self) -> Result<(), String> {
        let data = node::read(0, node::size())?;
        if self.node_type == ATOMIC_COORDINATES {
            let coordinates = AtomicCoordinates::from_layout(&data)?;
            if !coordinates.atomic_num.is_empty() {
                self.scene
                    .load_atomic_coordinates(&self.device, &self.settings, coordinates);
            }
        } else {
            self.scene.load_volume_cube(VolumeCube::from_layout(&data)?);
        }
        Ok(())
    }

    /// The node was changed by another window.
    fn node_changed(&mut self) -> Result<(), String> {
        let changes = node::changes();
        if self.node_type != ATOMIC_COORDINATES {
            return Ok(());
        }
        let coordinates = AtomicCoordinates::from_layout(&node::read(0, node::size())?)?;
        if self.scene.molecule.is_none() {
            if !coordinates.atomic_num.is_empty() {
                self.scene
                    .load_atomic_coordinates(&self.device, &self.settings, coordinates);
            }
            return Ok(());
        }
        self.scene
            .update_molecule(coordinates, &changes, &self.device, &self.settings)
    }

    fn render(&mut self) {
        self.scene
            .render(&self.surface, &self.device, &self.queue, &self.settings, 0);
    }

    async fn pick(&mut self, x: i32, y: i32) -> usize {
        if x < 0 || y < 0 {
            return 0;
        }
        match self.scene.submit_pick(x as u32, y as u32, &self.device, &self.queue) {
            Some(pending) => scene::finish_pick(pending).await,
            None => 0,
        }
    }

    /// The view has changed by the mouse or the keyboard: the panel follows it.
    fn view_changed(&self) {
        send_panel_patch(panel::view_values(self));
    }

    fn zoom(&mut self, factor: f32) {
        self.scene.transform.scale(Vec3::new(factor, factor, factor));
    }

    /// What the held keys do in a frame; returns whether any of them is held.
    fn apply_held_keys(&mut self) -> bool {
        if self.held_keys.is_empty() {
            return false;
        }
        for key in self.held_keys.clone() {
            match key {
                KEY_UP => self.scene.transform.rotate(-ROTATION_SPEED, 0.0, 0.0),
                KEY_DOWN => self.scene.transform.rotate(ROTATION_SPEED, 0.0, 0.0),
                KEY_LEFT => self.scene.transform.rotate(0.0, -ROTATION_SPEED, 0.0),
                KEY_RIGHT => self.scene.transform.rotate(0.0, ROTATION_SPEED, 0.0),
                KEY_EQUAL => self.zoom(1.0 + ZOOM_STEP),
                KEY_MINUS => self.zoom(1.0 - ZOOM_STEP),
                _ => {}
            }
        }
        self.view_changed();
        true
    }
}

fn send_panel_patch(operations: Vec<Value>) {
    if !operations.is_empty() {
        ui::panel_patch(&Value::Array(operations).to_string());
    }
}

fn with<R>(f: impl FnOnce(&mut Visualizer) -> R) -> Option<R> {
    VISUALIZER.with_borrow_mut(|v| v.as_mut().map(f))
}

pub fn frame() -> u32 {
    with(|v| {
        let version = node::version();
        if version != v.version {
            v.version = version;
            if let Err(error) = v.node_changed() {
                ui::notify(0, &format!("Molecular Visualizer: {error}"));
            }
        }
        let held = v.apply_held_keys();
        v.render();
        if held { NEXT_FRAME } else { 0 }
    })
    .unwrap_or(0)
}

pub fn resize(width: u32, height: u32) {
    with(|v| {
        v.config.width = width.max(1);
        v.config.height = height.max(1);
        v.surface.configure(&v.device, &v.config);
        v.scene.resize(&v.device, &v.queue, &v.config);
        v.scene.projection_manager.set_viewport(v.config.width, v.config.height);
    });
}

pub async fn mouse(kind: u32, x: i32, y: i32, buttons: u32) {
    // taken out while a GPU read-back is awaited (the host makes no other call meanwhile)
    let Some(mut v) = VISUALIZER.take() else { return };
    mouse_event(&mut v, kind, x, y, buttons).await;
    VISUALIZER.set(Some(v));
}

async fn mouse_event(v: &mut Visualizer, kind: u32, x: i32, y: i32, buttons: u32) {
    let (fx, fy) = (x as f32, y as f32);
    match kind {
        // press (or Qt's double click, which replaces the second press)
        0 | 3 if buttons & 1 != 0 => {
            v.drag = Some((fx, fy));
            v.dragged = false;
        }
        1 if buttons & 1 != 0 => {
            if let Some((last_x, last_y)) = v.drag {
                // the coordinates are in physical pixels
                let speed = ROTATION_SPEED / canvas::device_pixel_ratio();
                v.scene
                    .transform
                    .rotate((fy - last_y) * speed, (fx - last_x) * speed, 0.0);
                v.drag = Some((fx, fy));
                v.dragged = true;
                v.view_changed();
            }
        }
        1 => {
            let atom = v.pick(x, y).await;
            v.scene.apply_hover(atom, &v.device, &v.settings);
        }
        2 => {
            if v.drag.is_some() && !v.dragged {
                let atom = v.pick(x, y).await;
                v.scene.apply_selection(atom, &v.device, &v.settings);
            }
            v.drag = None;
        }
        _ => {}
    }
}

pub fn wheel(_x: i32, _y: i32, delta: i32) {
    with(|v| {
        if delta != 0 {
            v.zoom(if delta > 0 { 1.0 + ZOOM_STEP } else { 1.0 - ZOOM_STEP });
            v.view_changed();
        }
    });
}

pub fn key(kind: u32, key: u32, modifiers: u32) {
    with(|v| match kind {
        0 if modifiers & !KEYPAD_MODIFIER == 0 => {
            if !v.held_keys.contains(&key) {
                v.held_keys.push(key);
            }
        }
        1 => v.held_keys.retain(|&held| held != key),
        // the window lost the keyboard: the releases will not come
        2 => v.held_keys.clear(),
        _ => {}
    });
}

pub fn panel_blocks() -> Option<String> {
    with(|v| panel::blocks(v).to_string())
}

pub fn context_menu() -> Option<String> {
    Some(menu::items().to_string())
}

pub async fn panel_action(action: &str, payload: &str) {
    // taken out while a GPU read-back is awaited (saving an image)
    let Some(mut v) = VISUALIZER.take() else { return };
    let payload: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
    actions::apply(&mut v, action, &payload).await;
    VISUALIZER.set(Some(v));
}

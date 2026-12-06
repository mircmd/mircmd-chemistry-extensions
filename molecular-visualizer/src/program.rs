// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The program: one process serves all windows of the visualizer. The GPU device is shared
//! ([`Gpu`]), each window has its own scene ([`Visualizer`]).
//!
//! - the window shows a coordinate set of its subtree (navigation.rs) and the volume cube at its
//!   root; the data of the nodes is read from the host's shared memory in the binary layouts of
//!   mircmd-chemistry-data, and the changes other windows make are applied to the molecule, which
//!   keeps the selection, the cloaked atoms, the labels and the edited bonds;
//! - a frame is rendered into an offscreen texture and read back into the window's frame;
//! - drag rotates the scene, the wheel scales it, the arrows and `=`/`-` do both while they are held;
//! - the atom under the cursor is found on the GPU (a picking pass, read back) and highlighted with
//!   a hint (its symbol and number); a click without a drag selects it;
//! - the control panel, the context menu and the dialogs, shown by the host with Qt, are described in
//!   panel.rs, menu.rs and dialogs.rs; their events are applied in actions.rs.

mod actions;
mod dialogs;
mod menu;
mod navigation;
mod panel;

use mircmd_chemistry_data::VOLUME_CUBE;
use mircmd_extension_sdk_wgpu::{FORMAT, Readback};
use mircmd_extension_sdk::input::{Button, Key, KeyEvent, Pointer, PointerKind, Wheel};
use mircmd_extension_sdk::program::{self, Program, Window};
use mircmd_extension_sdk::{Channel, Frame, NodeId, Rendered, TreeOp};
use serde_json::Value;

use crate::config::Config;
use crate::core::Vec3;
use crate::renderer::Renderer;
use crate::scene::Scene;
use crate::shared_lib::types::{AtomicCoordinates, VolumeCube};
use navigation::Navigation;

/// Degrees of rotation per logical pixel of a drag, and per frame of a held arrow key.
const ROTATION_SPEED: f32 = 0.5;
/// The change of the scale per notch of the wheel, and per frame of a held key.
const ZOOM_STEP: f32 = 0.05;
/// Asks for the next frame as soon as this one is shown.
const NEXT_FRAME: u32 = 1;

/// The GPU, shared by the windows.
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// A window of the visualizer.
pub struct Visualizer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The size and the format of the frames; there is no surface, the frames go to `target`.
    config: wgpu::SurfaceConfiguration,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback: Readback,
    dpr: f32,
    scene: Scene,
    settings: Config,
    navigation: Navigation,
    drag: Option<(f32, f32)>,
    dragged: bool,
    held_keys: Vec<Key>,
    /// Something the frame shows has changed since the last frame drawn: otherwise `render` draws
    /// nothing and answers "unchanged" (a mouse move that highlights no other atom).
    redraw: bool,
    /// The version of the data of the shown coordinate set in the scene.
    shown_version: u64,
    panel: panel::State,
    dialog: dialogs::State,
}

pub fn run() {
    program::run::<Visualizer>();
}

impl Program for Visualizer {
    type Shared = Gpu;

    fn shared() -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .map_err(|error| format!("No GPU adapter: {error}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|error| format!("No GPU device: {error}"))?;
        Ok(Gpu { device, queue })
    }

    fn open(gpu: &mut Gpu, window: &mut Window) -> Result<Self, String> {
        let root = window.tree();
        let navigation = Navigation::new(root);
        let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format: FORMAT,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        let (target, target_view) = Renderer::create_color_target(&device, config.width, config.height, FORMAT);
        let mut scene = Scene::new(&device, &queue, &config);
        scene.projection_manager.set_viewport(config.width, config.height);
        let settings = Config::new();
        let panel = panel::State::new(&settings);
        let mut visualizer = Visualizer {
            device,
            queue,
            config,
            target,
            target_view,
            readback: Readback::new(),
            dpr: 1.0,
            scene,
            settings,
            navigation,
            drag: None,
            dragged: false,
            held_keys: Vec::new(),
            redraw: true,
            shown_version: 0,
            panel,
            dialog: dialogs::State::default(),
        };
        visualizer.load(window)?;
        actions::adjust_axes_length(&mut visualizer);
        Ok(visualizer)
    }

    fn render(&mut self, _gpu: &mut Gpu, window: &mut Window, frame: &mut Frame) -> Result<Rendered, String> {
        self.dpr = frame.dpr.max(0.5); // only the speed of rotation by the mouse depends on it
        let resized = self.resize(frame.width as u32, frame.height as u32);
        let held = self.apply_held_keys(window);
        if !(self.redraw || resized || held) {
            return Ok(Rendered::unchanged());
        }
        self.redraw = false;
        self.scene
            .render(&self.target_view, &self.device, &self.queue, &self.settings, 0);
        if let Err(error) = self.readback.copy(&self.device, &self.queue, &self.target, frame) {
            window.notify(Channel::Console, &format!("Molecular Visualizer: {error}"));
        }
        Ok(if held { Rendered::again_in(NEXT_FRAME) } else { Rendered::when_needed() })
    }

    fn tree_changed(&mut self, _gpu: &mut Gpu, window: &mut Window, ops: &[TreeOp]) {
        self.redraw = true;
        if ops.iter().any(|op| matches!(op, TreeOp::Insert { .. })) && self.navigation.update(window.tree()) {
            self.coordinates_shown(window);
        }
        let Some(shown) = self.navigation.shown() else { return };
        let changes: Vec<(u64, Value)> = ops
            .iter()
            .filter_map(|op| match op {
                TreeOp::Data { id, version, details, .. } if *id == shown => Some((*version, details.clone())),
                _ => None,
            })
            .collect();
        if !changes.is_empty()
            && let Err(error) = self.coordinates_changed(window, shown, &changes)
        {
            window.notify(Channel::Console, &format!("Molecular Visualizer: {error}"));
        }
    }

    fn pointer(&mut self, _gpu: &mut Gpu, window: &mut Window, event: &Pointer) {
        let (x, y) = (event.x, event.y);
        match event.kind {
            // a double click comes instead of the second press
            PointerKind::Press | PointerKind::DoubleClick if event.button == Some(Button::Left) => {
                self.drag = Some((x, y));
                self.dragged = false;
            }
            PointerKind::Move if event.buttons.left => {
                if let Some((last_x, last_y)) = self.drag {
                    // the coordinates are in physical pixels
                    let speed = ROTATION_SPEED / self.dpr;
                    self.scene
                        .transform
                        .rotate((y - last_y) * speed, (x - last_x) * speed, 0.0);
                    self.drag = Some((x, y));
                    self.dragged = true;
                    self.redraw = true;
                    self.view_changed(window);
                }
            }
            PointerKind::Move => {
                let atom = self.pick(x, y);
                self.redraw |= self.scene.apply_hover(atom, &self.device, &self.settings).1;
            }
            PointerKind::Release if event.button == Some(Button::Left) => {
                if self.drag.is_some() && !self.dragged {
                    let atom = self.pick(x, y);
                    self.redraw |= self.scene.apply_selection(atom, &self.device, &self.settings);
                }
                self.drag = None;
            }
            PointerKind::Leave => {
                self.redraw |= self.scene.apply_hover(0, &self.device, &self.settings).1;
            }
            _ => {}
        }
    }

    fn wheel(&mut self, _gpu: &mut Gpu, window: &mut Window, event: &Wheel) {
        if event.dy != 0.0 {
            // a notch is a step; a touchpad's fractions of a notch are fractions of a step
            self.zoom((1.0 + ZOOM_STEP).powf(event.dy));
            self.redraw = true;
            self.view_changed(window);
        }
    }

    fn key(&mut self, _gpu: &mut Gpu, _window: &mut Window, event: &KeyEvent) {
        if !held_key(&event.key) {
            return;
        }
        if event.pressed && event.modifiers.is_empty() {
            if !self.held_keys.contains(&event.key) {
                self.held_keys.push(event.key.clone());
            }
        } else if !event.pressed {
            self.held_keys.retain(|held| *held != event.key);
        }
    }

    fn focus(&mut self, _gpu: &mut Gpu, _window: &mut Window, focused: bool) {
        if !focused {
            // the releases will not come
            self.held_keys.clear();
        }
    }

    fn control_panel(&mut self, _gpu: &mut Gpu, _window: &mut Window) -> Option<Value> {
        Some(panel::blocks(self))
    }

    fn context_menu(&mut self, _gpu: &mut Gpu, _window: &mut Window) -> Option<Value> {
        Some(menu::items())
    }

    fn action(&mut self, _gpu: &mut Gpu, window: &mut Window, action: &str, payload: &Value) {
        self.redraw = true; // any action may change the scene
        actions::apply(self, window, action, payload);
    }
}

/// The details of the changes newer than `shown` (the version in the scene) to apply to the data of
/// `version`; None if there are none. The details describe the data only if it has no later change
/// (a write after the notice): otherwise the change counts as unknown, null.
fn new_details(changes: &[(u64, Value)], shown: u64, version: u64) -> Option<Vec<Value>> {
    let new: Vec<&(u64, Value)> = changes.iter().filter(|(v, _)| *v > shown).collect();
    let &&(last, _) = new.last()?;
    Some(if last == version { new.iter().map(|(_, details)| details.clone()).collect() } else { vec![Value::Null] })
}

/// The keys that rotate and scale the scene while they are held.
fn held_key(key: &Key) -> bool {
    matches!(key, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight)
        || key.is_char('=')
        || key.is_char('-')
}

impl Visualizer {
    /// Builds the scene at start: the volume cube at the root and the shown coordinate set.
    fn load(&mut self, window: &mut Window) -> Result<(), String> {
        let root = window.tree().id;
        if window.tree().node_type == VOLUME_CUBE {
            let data = window.node_data(root)?;
            self.scene.load_volume_cube(VolumeCube::from_layout(&data)?);
        }
        self.show_coordinates(window, true)?;
        window.show_node(self.navigation.shown().unwrap_or(root));
        Ok(())
    }

    /// Builds the molecule of the shown coordinate set; `reset_camera` sets the camera up for it.
    fn show_coordinates(&mut self, window: &mut Window, reset_camera: bool) -> Result<(), String> {
        let (coordinates, version) = match self.navigation.shown() {
            Some(id) => {
                let data = window.node_data(id)?;
                (AtomicCoordinates::from_layout(&data)?, data.version())
            }
            None => (AtomicCoordinates::default(), 0),
        };
        self.shown_version = version;
        self.scene
            .show_atomic_coordinates(&self.device, &self.settings, coordinates, reset_camera);
        Ok(())
    }

    /// The shown coordinate set has changed (the menu or a new import): the camera stays.
    fn coordinates_shown(&mut self, window: &mut Window) {
        if let Err(error) = self.show_coordinates(window, false) {
            window.notify(Channel::Console, &format!("Molecular Visualizer: {error}"));
        }
        window.show_node(self.navigation.shown().unwrap_or(window.tree().id));
    }

    /// Another window has changed the shown coordinates: the version and the details of each change,
    /// null if unknown.
    fn coordinates_changed(&mut self, window: &mut Window, id: NodeId, changes: &[(u64, Value)]) -> Result<(), String> {
        let data = window.node_data(id)?;
        let (coordinates, version) = (AtomicCoordinates::from_layout(&data)?, data.version());
        drop(data);
        let Some(details) = new_details(changes, self.shown_version, version) else {
            return Ok(()); // the scene already has these changes
        };
        self.shown_version = version;
        if self.scene.molecule.is_none() {
            self.scene
                .show_atomic_coordinates(&self.device, &self.settings, coordinates, true);
            return Ok(());
        }
        self.scene
            .update_molecule(coordinates, &details, &self.device, &self.settings)
    }

    /// Follows the size of the frame; true if it has changed.
    fn resize(&mut self, width: u32, height: u32) -> bool {
        let (width, height) = (width.max(1), height.max(1));
        if (width, height) == (self.config.width, self.config.height) {
            return false;
        }
        self.config.width = width;
        self.config.height = height;
        (self.target, self.target_view) = Renderer::create_color_target(&self.device, width, height, FORMAT);
        self.scene.resize(&self.device, &self.queue, &self.config);
        self.scene.projection_manager.set_viewport(width, height);
        true
    }

    /// The atom under a point of the frame (0: none).
    fn pick(&mut self, x: f32, y: f32) -> usize {
        if x < 0.0 || y < 0.0 {
            return 0;
        }
        self.scene.pick(x as u32, y as u32, &self.device, &self.queue)
    }

    /// The view has changed by the mouse or the keyboard: the panel follows it.
    fn view_changed(&self, window: &Window) {
        send_panel_patch(window, panel::view_values(self));
    }

    fn zoom(&mut self, factor: f32) {
        self.scene.transform.scale(Vec3::new(factor, factor, factor));
    }

    /// What the held keys do in a frame; returns whether any of them is held.
    fn apply_held_keys(&mut self, window: &Window) -> bool {
        if self.held_keys.is_empty() {
            return false;
        }
        for key in self.held_keys.clone() {
            match key {
                Key::ArrowUp => self.scene.transform.rotate(-ROTATION_SPEED, 0.0, 0.0),
                Key::ArrowDown => self.scene.transform.rotate(ROTATION_SPEED, 0.0, 0.0),
                Key::ArrowLeft => self.scene.transform.rotate(0.0, -ROTATION_SPEED, 0.0),
                Key::ArrowRight => self.scene.transform.rotate(0.0, ROTATION_SPEED, 0.0),
                key if key.is_char('=') => self.zoom(1.0 + ZOOM_STEP),
                key if key.is_char('-') => self.zoom(1.0 - ZOOM_STEP),
                _ => {}
            }
        }
        self.view_changed(window);
        true
    }
}

fn send_panel_patch(window: &Window, operations: Vec<Value>) {
    if !operations.is_empty() {
        window.panel_patch(&Value::Array(operations));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn details_apply_only_to_the_data_they_describe() {
        let changes = [(5, json!({"action": "remove_atoms", "indices": [0]})), (6, json!({"action": "add_atom"}))];
        // the data has both changes and nothing later
        assert_eq!(new_details(&changes, 4, 6), Some(vec![changes[0].1.clone(), changes[1].1.clone()]));
        // the first change is in the scene already
        assert_eq!(new_details(&changes, 5, 6), Some(vec![changes[1].1.clone()]));
        // a write after the notice: the data is ahead of the details, the change counts as unknown
        assert_eq!(new_details(&changes, 4, 7), Some(vec![Value::Null]));
        // the scene read these changes earlier
        assert_eq!(new_details(&changes, 7, 7), None);
    }
}

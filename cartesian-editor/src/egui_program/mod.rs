// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The editor as an SDK program with an egui interface.
//!
//! egui needs no OS, no GPU and no font files: it turns the interface into triangles and textures,
//! and a small software rasterizer ([`raster`]) draws them into the host's frame. `EguiProgram`
//! adapts an [`EguiApp`] to the SDK's `program::Program`: Qt's mouse, wheel and keys become egui
//! events, egui's output becomes the frame. The control panel, shown by the host with Qt, passes
//! through to the app.

mod raster;

use mircmd_extension_sdk::program::{Context, Frame, Modifiers, Mouse, Program};
use egui::{Event, Key, PointerButton, Pos2, RawInput, Rect, Vec2};
use serde_json::Value;
use std::collections::HashMap;

pub trait EguiApp: Sized + 'static {
    fn config_schema() -> Option<&'static str> {
        None
    }

    fn new(context: Context, ctx: &egui::Context) -> Result<Self, String>;

    /// The node was changed by another window: `program::node_data()` shows the new data.
    fn data_changed(&mut self, _details: Option<&str>) {}

    /// Builds the interface of a frame.
    fn ui(&mut self, ui: &mut egui::Ui);

    /// The blocks of the control panel, see `Program::control_panel`.
    fn control_panel(&self) -> Option<Value> {
        None
    }

    /// An event of a widget of the control panel, see `Program::action`.
    fn action(&mut self, _action: &str, _payload: &Value) {}
}

pub struct EguiProgram<A> {
    app: A,
    ctx: egui::Context,
    textures: HashMap<egui::TextureId, raster::Texture>,
    events: Vec<Event>,
    buttons: u32,
    dpr: f32,
    modifiers: egui::Modifiers,
}

impl<A> EguiProgram<A> {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(x / self.dpr, y / self.dpr)
    }
}

const BUTTONS: [(u32, PointerButton); 3] = [(1, PointerButton::Primary), (2, PointerButton::Secondary), (4, PointerButton::Middle)];

impl<A: EguiApp> Program for EguiProgram<A> {
    fn config_schema() -> Option<&'static str> {
        A::config_schema()
    }

    fn new(context: Context) -> Result<Self, String> {
        let ctx = egui::Context::default();
        let app = A::new(context, &ctx)?;
        Ok(EguiProgram {
            app,
            ctx,
            textures: HashMap::new(),
            events: Vec::new(),
            buttons: 0,
            dpr: 1.0,
            modifiers: egui::Modifiers::NONE,
        })
    }

    fn data_changed(&mut self, details: Option<&str>) {
        self.app.data_changed(details);
    }

    fn control_panel(&self) -> Option<Value> {
        self.app.control_panel()
    }

    fn action(&mut self, action: &str, payload: &Value) {
        self.app.action(action, payload);
    }

    fn render(&mut self, frame: Frame<'_>) -> u32 {
        let dpr = frame.dpr.max(0.5);
        self.dpr = dpr;
        let size = Vec2::new(frame.width as f32 / dpr, frame.height as f32 / dpr);
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            max_texture_side: Some(4096),
            time: Some(mircmd_extension_sdk::time()),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(dpr);

        let app = &mut self.app;
        let output = self.ctx.run_ui(input, |ui| app.ui(ui));

        raster::set_textures(&mut self.textures, &output.textures_delta);
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        raster::paint(frame.pixels, frame.width, frame.height, output.pixels_per_point, &primitives, &self.textures);
        raster::free_textures(&mut self.textures, &output.textures_delta);

        match output.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay) {
            Some(delay) if delay.as_secs() < 60 => (delay.as_millis() as u32).max(1),
            _ => 0,
        }
    }

    fn mouse(&mut self, kind: Mouse, x: f32, y: f32, buttons: u32, _modifiers: Modifiers) {
        let pos = self.pos(x, y);
        self.events.push(Event::PointerMoved(pos));
        // Qt sends a double click instead of the second press; egui detects double clicks itself
        let (before, after) = (self.buttons, if kind == Mouse::DoubleClick { buttons | 1 } else { buttons });
        for (bit, button) in BUTTONS {
            let pressed = matches!(kind, Mouse::Press | Mouse::DoubleClick)
                && after & bit != 0
                && (before & bit == 0 || kind == Mouse::DoubleClick);
            let released = kind == Mouse::Release && before & bit != 0 && after & bit == 0;
            if pressed || released {
                self.events.push(Event::PointerButton { pos, button, pressed, modifiers: self.modifiers });
            }
        }
        self.buttons = after;
    }

    fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, _modifiers: Modifiers) {
        let pos = self.pos(x, y);
        self.events.push(Event::PointerMoved(pos));
        self.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(dx, dy) / 120.0 * 50.0,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: self.modifiers,
        });
    }

    fn key(&mut self, pressed: bool, key: u32, modifiers: Modifiers, text: &str) {
        // Qt reports Cmd as Control on macOS; egui's `command` is the platform's shortcut key
        let mods = egui::Modifiers {
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            mac_cmd: false,
            command: modifiers.ctrl,
        };
        if mods != self.modifiers {
            self.modifiers = mods;
            self.events.push(Event::ModifiersChanged(mods));
        }
        if let Some(key) = qt_key(key) {
            self.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods });
            if pressed && mods.command {
                match key {
                    Key::C => self.events.push(Event::Copy),
                    Key::X => self.events.push(Event::Cut),
                    _ => {}
                }
            }
        }
        if pressed && !mods.command && !text.is_empty() && !text.chars().any(char::is_control) {
            self.events.push(Event::Text(text.into()));
        }
    }
}

fn qt_key(code: u32) -> Option<Key> {
    Some(match code {
        0x0100_0000 => Key::Escape,
        0x0100_0001 | 0x0100_0002 => Key::Tab,
        0x0100_0003 => Key::Backspace,
        0x0100_0004 | 0x0100_0005 => Key::Enter,
        0x0100_0007 => Key::Delete,
        0x0100_0010 => Key::Home,
        0x0100_0011 => Key::End,
        0x0100_0012 => Key::ArrowLeft,
        0x0100_0013 => Key::ArrowUp,
        0x0100_0014 => Key::ArrowRight,
        0x0100_0015 => Key::ArrowDown,
        0x0100_0016 => Key::PageUp,
        0x0100_0017 => Key::PageDown,
        0x0100_0031 => Key::F2,
        0x20 => Key::Space,
        0x30..=0x39 | 0x41..=0x5A => return Key::from_name(&char::from(code as u8).to_string()),
        0x2D => Key::Minus,
        0x2E => Key::Period,
        _ => return None,
    })
}

// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! An egui interface as an SDK program.
//!
//! egui needs no GPU and no font files: it turns the interface into triangles and textures, and a
//! small software rasterizer ([`raster`]) draws them into the host's frame. `EguiProgram` adapts an
//! [`EguiApp`] to the SDK's `program::Program`: the host's pointer, wheel and keys become egui
//! events, egui's output becomes the frame, copied text goes to the system clipboard. The control
//! panel, shown by the host with Qt, passes through to the app.

mod raster;

use egui::{Event, Key, PointerButton, Pos2, RawInput, Rect, Vec2};
use mircmd_extension_sdk::input::{self, Button, KeyEvent, Pointer, PointerKind, Wheel};
use mircmd_extension_sdk::program::{Program, Window};
use mircmd_extension_sdk::{Frame, Level, Rendered, TreeOp};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Instant;

/// Points of scrolling per notch of the wheel.
const POINTS_PER_NOTCH: f32 = 50.0;

pub trait EguiApp: Sized {
    fn open(window: &mut Window, ctx: &egui::Context) -> Result<Self, String>;

    /// The window's subtree has changed (another window changed the data, say).
    fn tree_changed(&mut self, _window: &mut Window, _ops: &[TreeOp]) {}

    /// Builds the interface of a frame.
    fn ui(&mut self, ui: &mut egui::Ui, window: &mut Window);

    /// The blocks of the control panel, see `Program::control_panel`.
    fn control_panel(&mut self, _window: &mut Window) -> Option<Value> {
        None
    }

    /// An event of a widget of the control panel, see `Program::action`.
    fn action(&mut self, _window: &mut Window, _action: &str, _payload: &Value) {}
}

/// What the windows of the process share: the system clipboard.
pub struct Shared {
    clipboard: Option<arboard::Clipboard>,
}

impl Shared {
    fn paste(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.get_text().ok()
    }
}

pub struct EguiProgram<A> {
    app: A,
    ctx: egui::Context,
    textures: HashMap<egui::TextureId, raster::Texture>,
    events: Vec<Event>,
    dpr: f32,
    modifiers: egui::Modifiers,
    focused: bool,
    start: Instant,
}

impl<A> EguiProgram<A> {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(x / self.dpr, y / self.dpr)
    }

    fn set_modifiers(&mut self, modifiers: input::Modifiers) {
        let modifiers = egui::Modifiers {
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            mac_cmd: cfg!(target_os = "macos") && modifiers.meta,
            // the platform's shortcut key: Cmd on macOS, Ctrl elsewhere
            command: modifiers.command(),
        };
        if modifiers != self.modifiers {
            self.modifiers = modifiers;
            self.events.push(Event::ModifiersChanged(modifiers));
        }
    }
}

/// egui's button for a button the host names; None for a button added to the protocol later.
fn pointer_button(button: Button) -> Option<PointerButton> {
    Some(match button {
        Button::Left => PointerButton::Primary,
        Button::Right => PointerButton::Secondary,
        Button::Middle => PointerButton::Middle,
        _ => return None,
    })
}

impl<A: EguiApp> Program for EguiProgram<A> {
    type Shared = Shared;

    fn shared() -> Result<Shared, String> {
        // without a clipboard (no display server, say) copy and paste do nothing; stderr goes to the
        // host's log
        let clipboard = match arboard::Clipboard::new() {
            Ok(clipboard) => Some(clipboard),
            Err(error) => {
                eprintln!("no system clipboard: {error}");
                None
            }
        };
        Ok(Shared { clipboard })
    }

    fn open(_shared: &mut Shared, window: &mut Window) -> Result<Self, String> {
        let ctx = egui::Context::default();
        let app = A::open(window, &ctx)?;
        Ok(EguiProgram {
            app,
            ctx,
            textures: HashMap::new(),
            events: Vec::new(),
            dpr: 1.0,
            modifiers: egui::Modifiers::NONE,
            focused: true,
            start: Instant::now(),
        })
    }

    fn render(&mut self, shared: &mut Shared, window: &mut Window, frame: &mut Frame) -> Result<Rendered, String> {
        let dpr = frame.dpr.max(0.5);
        self.dpr = dpr;
        let size = Vec2::new(frame.width as f32 / dpr, frame.height as f32 / dpr);
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            max_texture_side: Some(4096),
            time: Some(self.start.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused: self.focused,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(dpr);

        let app = &mut self.app;
        let output = self.ctx.run_ui(input, |ui| app.ui(ui, window));

        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command
                && let Some(clipboard) = shared.clipboard.as_mut()
                && let Err(error) = clipboard.set_text(text.clone())
            {
                window.log(Level::Warning, &format!("Cannot copy to the clipboard: {error}"));
            }
        }
        raster::set_textures(&mut self.textures, &output.textures_delta);
        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        raster::paint(frame.pixels, frame.width, frame.height, output.pixels_per_point, &primitives, &self.textures);
        raster::free_textures(&mut self.textures, &output.textures_delta);

        Ok(match output.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay) {
            Some(delay) if delay.as_secs() < 60 => Rendered::again_in((delay.as_millis() as u32).max(1)),
            _ => Rendered::when_needed(),
        })
    }

    fn tree_changed(&mut self, _shared: &mut Shared, window: &mut Window, ops: &[TreeOp]) {
        self.app.tree_changed(window, ops);
    }

    fn pointer(&mut self, _shared: &mut Shared, _window: &mut Window, event: &Pointer) {
        self.set_modifiers(event.modifiers);
        let pos = self.pos(event.x, event.y);
        if event.kind == PointerKind::Leave {
            self.events.push(Event::PointerGone);
            return;
        }
        self.events.push(Event::PointerMoved(pos));
        // a double click comes instead of the second press; egui detects double clicks itself
        let pressed = match event.kind {
            PointerKind::Press | PointerKind::DoubleClick => true,
            PointerKind::Release => false,
            _ => return, // moves, the leave, kinds added to the protocol later
        };
        if let Some(button) = event.button.and_then(pointer_button) {
            self.events.push(Event::PointerButton { pos, button, pressed, modifiers: self.modifiers });
        }
    }

    fn wheel(&mut self, _shared: &mut Shared, _window: &mut Window, event: &Wheel) {
        self.set_modifiers(event.modifiers);
        let pos = self.pos(event.x, event.y);
        self.events.push(Event::PointerMoved(pos));
        // a touchpad's pixels when it reports them, else the notches of the wheel
        let delta = if event.px != 0.0 || event.py != 0.0 {
            Vec2::new(event.px, event.py) / self.dpr
        } else {
            Vec2::new(event.dx, event.dy) * POINTS_PER_NOTCH
        };
        self.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: self.modifiers,
        });
    }

    fn key(&mut self, shared: &mut Shared, _window: &mut Window, event: &KeyEvent) {
        self.set_modifiers(event.modifiers);
        let mods = self.modifiers;
        if let Some(key) = egui_key(&event.key) {
            self.events.push(Event::Key { key, physical_key: None, pressed: event.pressed, repeat: event.repeat, modifiers: mods });
            if event.pressed && mods.command {
                match key {
                    Key::C => self.events.push(Event::Copy),
                    Key::X => self.events.push(Event::Cut),
                    Key::V => {
                        if let Some(text) = shared.paste() {
                            self.events.push(Event::Paste(text));
                        }
                    }
                    _ => {}
                }
            }
        }
        let text = &event.text;
        if event.pressed && !mods.command && !text.is_empty() && !text.chars().any(char::is_control) {
            self.events.push(Event::Text(text.clone()));
        }
    }

    fn focus(&mut self, _shared: &mut Shared, _window: &mut Window, focused: bool) {
        self.focused = focused;
        self.events.push(Event::WindowFocused(focused));
        if !focused {
            // the releases of the held keys will not come
            self.set_modifiers(input::Modifiers::NONE);
        }
    }

    fn control_panel(&mut self, _shared: &mut Shared, window: &mut Window) -> Option<Value> {
        self.app.control_panel(window)
    }

    fn action(&mut self, _shared: &mut Shared, window: &mut Window, action: &str, payload: &Value) {
        self.app.action(window, action, payload);
    }
}

/// egui's key for a key the host names as W3C does.
fn egui_key(key: &input::Key) -> Option<Key> {
    use input::Key as K;
    Some(match key {
        K::Character(text) => return Key::from_name(text),
        K::Escape => Key::Escape,
        K::Tab => Key::Tab,
        K::Backspace => Key::Backspace,
        K::Enter => Key::Enter,
        K::Insert => Key::Insert,
        K::Delete => Key::Delete,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::ArrowLeft => Key::ArrowLeft,
        K::ArrowUp => Key::ArrowUp,
        K::ArrowRight => Key::ArrowRight,
        K::ArrowDown => Key::ArrowDown,
        K::F(_) => return Key::from_name(&key.name()),
        _ => return None, // modifiers, unidentified keys, keys added to the protocol later
    })
}

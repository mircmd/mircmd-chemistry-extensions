// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Cartesian Editor: a program for `mircmd:chemistry:atomic_coordinates` (process protocol v1).
//!
//! An egui interface drawn into the window's frame (egui_program). The window edits the root node
//! of its subtree: the atoms are read in place from the node's shared memory, edits go through the
//! host, which notifies the other windows of the node. The control panel, which the host shows with
//! Qt, has one block: the number of decimals of the coordinates.

mod editor;
mod egui_program;
mod elements;
mod ui;

use editor::DECIMALS;
use egui_program::{EguiApp, EguiProgram};
use mircmd_extension_sdk::program::{self, Window};
use mircmd_extension_sdk::TreeOp;
use serde_json::{Value, json};
use ui::Ui;

struct CartesianEditor {
    ui: Ui,
}

impl EguiApp for CartesianEditor {
    fn open(window: &mut Window, ctx: &egui::Context) -> Result<Self, String> {
        // light, as the rest of the application's interface
        ctx.set_theme(egui::Theme::Light);
        Ok(CartesianEditor { ui: Ui::open(window)? })
    }

    fn tree_changed(&mut self, window: &mut Window, ops: &[TreeOp]) {
        let node = self.ui.node();
        if ops.iter().any(|op| matches!(op, TreeOp::Data { id, .. } if *id == node)) {
            self.ui.reload(window);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, window: &mut Window) {
        self.ui.show(ui, window);
    }

    fn control_panel(&mut self, _window: &mut Window) -> Option<Value> {
        let decimals = json!({
            "type": "number_input_int", "id": "decimals", "value": self.ui.editor.decimals,
            "min_value": DECIMALS.start(), "max_value": DECIMALS.end(), "on_change": "set",
        });
        Some(json!([{
            "title": "General",
            "expanded": true,
            "item": {"type": "grid_layout", "id": "general", "items": [
                {"item": {"type": "label", "id": "decimals_label", "text": "Decimals:"}, "row": 0, "column": 0},
                {"item": decimals, "row": 0, "column": 1},
            ]},
        }]))
    }

    fn action(&mut self, _window: &mut Window, action: &str, payload: &Value) {
        if action == "decimals:set"
            && let Some(decimals) = payload["decimals"].as_u64()
        {
            self.ui.editor.decimals = (decimals as usize).clamp(*DECIMALS.start(), *DECIMALS.end());
        }
    }
}

fn main() {
    program::run::<EguiProgram<CartesianEditor>>();
}

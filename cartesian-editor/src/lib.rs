// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Cartesian Editor: a program for `mircmd:chemistry:atomic_coordinates` (protocol v1).
//!
//! A core wasm module with an egui interface drawn into the window's frame (egui_program). The atoms
//! are read in place from the node's shared memory; edits go through the host, which notifies the
//! other windows of the node. The control panel, which the host shows with Qt, has one block: the
//! number of decimals of the coordinates.

// The interface exists only in the wasm build; native builds run the editor's tests.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod editor;
#[cfg(target_arch = "wasm32")]
mod egui_program;
mod elements;
#[cfg(target_arch = "wasm32")]
mod ui;

#[cfg(target_arch = "wasm32")]
mod program {
    use crate::editor::{CONFIG_SCHEMA, DECIMALS, Editor};
    use crate::ui::Ui;
    use mircmd_chemistry_data::atomic_coordinates;
    use crate::egui_program::{EguiApp, EguiProgram};
    use mircmd_extension_sdk::program::{Context, node_data};
    use serde_json::{Value, json};

    pub struct CartesianEditor {
        ui: Ui,
    }

    impl EguiApp for CartesianEditor {
        fn config_schema() -> Option<&'static str> {
            Some(CONFIG_SCHEMA)
        }

        fn new(context: Context, ctx: &egui::Context) -> Result<Self, String> {
            // light, as the rest of the application's interface
            ctx.set_theme(egui::Theme::Light);
            let atoms = atomic_coordinates::view(node_data())?.len();
            Ok(CartesianEditor { ui: Ui::new(Editor::new(&context.config, atoms)?, context.writable) })
        }

        fn data_changed(&mut self, _details: Option<&str>) {
            if let Ok(view) = atomic_coordinates::view(node_data()) {
                self.ui.sync(view.len());
            }
        }

        fn ui(&mut self, ui: &mut egui::Ui) {
            self.ui.show(ui);
        }

        fn control_panel(&self) -> Option<Value> {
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

        fn action(&mut self, action: &str, payload: &Value) {
            if action == "decimals:set"
                && let Some(decimals) = payload["decimals"].as_u64()
            {
                self.ui.editor.decimals = (decimals as usize).clamp(*DECIMALS.start(), *DECIMALS.end());
            }
        }
    }

    mircmd_extension_sdk::export_program!(EguiProgram<CartesianEditor>);
}

// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The dialogs, which the host shows with Qt: described in JSON, their widgets and buttons come back
//! as actions (actions.rs). As in the Python visualizer.

use serde_json::{Value, json};

use super::panel::{Row, color, grid};
use crate::types::Color;

/// What an open dialog needs after it is shown.
#[derive(Default)]
pub(super) struct State {
    /// width / height of the image when the save dialog was opened
    pub image_ratio: f64,
    /// the tolerance of the bonds to return to on Cancel
    pub tolerance_before: f64,
}

pub(super) fn save_image(width: u32, height: u32, background: Color, path: &str) -> Value {
    let pixels = |id: &str, value: u32| {
        json!({
            "type": "number_input_int", "id": id, "value": value, "min_value": 1, "max_value": 100000,
            "suffix": " pixels", "on_change": "set", "collect": ["dialog_proportional"],
        })
    };
    let label = |id: &str, text: &str| json!({"type": "label", "id": id, "text": text});
    let stretch = |id: &str| json!({"type": "space", "id": id, "stretch": true});
    let plain = |items: Vec<Value>| -> Vec<Value> { items.into_iter().map(|item| json!({"item": item})).collect() };
    let options = json!({
        "type": "vertical_layout",
        "id": "dialog_options_layout",
        "items": [
            {"item": {"type": "checkbox", "id": "dialog_proportional", "text": "Proportional size", "state": "checked"}},
            {"item": {"type": "horizontal_layout", "id": "dialog_size", "items": plain(vec![
                label("dialog_width_label", "Width:"),
                pixels("dialog_width", width),
                label("dialog_height_label", "Height:"),
                pixels("dialog_height", height),
                stretch("dialog_size_end"),
            ])}},
            {"item": {"type": "horizontal_layout", "id": "dialog_background_row", "items": plain(vec![
                label("dialog_background_label", "Background color:"),
                color("dialog_background", background, true),
                stretch("dialog_background_end"),
            ])}},
            {"item": {"type": "checkbox", "id": "dialog_crop", "text": "Crop to content", "state": "checked"}},
        ],
    });
    json!({
        "id": "save_dialog",
        "title": "Save image",
        "buttons": ["save", "cancel"],
        "collect": ["dialog_width", "dialog_height", "dialog_background", "dialog_crop", "dialog_file"],
        "item": {
            "type": "vertical_layout",
            "id": "dialog_layout",
            "items": [
                {"align": "fill", "item": {"type": "group_box", "id": "dialog_options", "title": "Options", "item": options}},
                {"item": label("dialog_file_label", "Output file:")},
                {"align": "fill", "item": {"type": "file_input", "id": "dialog_file", "text": path}},
            ],
        },
    })
}

pub(super) fn build_bonds(tolerance: f64) -> Value {
    let label = |id: &str, text: &str, align: &str, column: u32| json!({"item": {"type": "label", "id": id, "text": text, "align": align}, "row": 2, "column": column, "align": "fill"});
    json!({
        "id": "bonds_dialog",
        "title": "Build bonds",
        "buttons": ["ok", "cancel"],
        "item": {
            "type": "grid_layout",
            "id": "dialog_grid",
            "items": [
                {
                    "item": {"type": "label", "id": "tolerance_label", "text": "Threshold for bond detection:", "align": "center"},
                    "row": 0, "column": 0, "column_span": 3, "align": "fill",
                },
                {
                    "item": {
                        "type": "slider", "id": "dialog_tolerance", "orientation": "horizontal", "decimals": 2,
                        "min_value": -1.0, "max_value": 1.0, "value": tolerance, "while_dragging": true,
                        "tick_interval": 1.0,
                        "on_change": "set", "bind": {"value": {"from": "dialog_tolerance_input"}},
                    },
                    "row": 1, "column": 0, "column_span": 3, "align": "fill",
                },
                {
                    "item": {
                        "type": "number_input_float", "id": "dialog_tolerance_input", "min_value": -1.0,
                        "max_value": 1.0, "value": tolerance, "step": 0.05, "decimals": 2,
                        "bind": {"value": {"from": "dialog_tolerance"}},
                    },
                    "row": 1, "column": 4,
                },
                label("tolerance_min", "-1.0", "left", 0),
                label("tolerance_middle", "0.0", "center", 1),
                label("tolerance_max", "1.0", "right", 2),
            ],
        },
    })
}

pub(super) fn cloak_by_type() -> Value {
    let rows = vec![Row::labeled(
        "Enter element symbol:",
        json!({"type": "text_input", "id": "dialog_symbol", "text": ""}),
    )];
    let mut dialog = json!({
        "id": "cloak_dialog",
        "title": "Cloak atoms by type",
        "buttons": ["ok", "cancel"],
        "collect": ["dialog_symbol"],
    });
    dialog["item"] = grid("dialog", rows);
    dialog
}

/// The Python visualizer's error window.
pub(super) fn error(title: &str, text: &str) -> Value {
    json!({"icon": "critical", "title": title, "text": text})
}

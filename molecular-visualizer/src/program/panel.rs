// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The control panel of the window, which the host shows with Qt: blocks of widgets described in
//! JSON (mircmd-app, docs/extensions/README.md, "Контрольная панель"), the same as in the Python
//! visualizer. The events of the widgets come back as actions (actions.rs). After each action the
//! program sends the current values of the widgets, except the one the user is changing: an action
//! may change more than its own widget (a style changes the background), and the panel then shows
//! what the window shows.

use serde_json::{Value, json};

use super::Visualizer;
use crate::config::Config;
use crate::types::Color;

const AXES: [&str; 3] = ["x", "y", "z"];
/// What the panel keeps between its widgets are built, for each window.
pub(super) struct State {
    pub isovalue: f64,
    pub color_1: Color,
    pub color_2: Color,
    pub inverse: bool,
    pub image_scale: f64,
    pub image_background: Color,
    pub image_crop: bool,
    pub image_index: u32,
    pub image_path: String,
}

impl State {
    pub fn new(settings: &Config) -> Self {
        let background = settings.style.background_color;
        State {
            isovalue: 0.05,
            color_1: Color::new(1.0, 0.0, 0.0, 200.0 / 255.0),
            color_2: Color::new(0.0, 0.0, 1.0, 200.0 / 255.0),
            inverse: false,
            image_scale: 1.0,
            image_background: Color::new(background.r, background.g, background.b, 0.0),
            image_crop: true,
            image_index: 1,
            image_path: "%n_%i.png".to_string(),
        }
    }
}

pub(super) fn blocks(v: &Visualizer) -> Value {
    Value::Array(vec![
        view(v),
        atom_labels(v),
        cubes_and_surfaces(v),
        image(v),
        coordinate_axes(v),
        appearance(v),
    ])
}

fn view(v: &Visualizer) -> Value {
    let transform = &v.scene.transform;
    let rotation = |label: &str, id: &str, value: f32, tooltip: &str| {
        Row::slider(label, id, value as f64, (-180.0, 180.0), 0.1, 1, None).label_tooltip(tooltip)
    };
    let rows = vec![
        rotation(
            "Rotation X:",
            "view_x",
            transform.pitch,
            "Rotation angle around the X-axis in window coordinates",
        ),
        rotation(
            "Rotation Y:",
            "view_y",
            transform.yaw,
            "Rotation angle around the Y-axis in window coordinates",
        ),
        rotation(
            "Rotation Z:",
            "view_z",
            transform.roll,
            "Rotation angle around the Z-axis in window coordinates",
        ),
        Row::slider(
            "Scale:",
            "view_scale",
            transform.scale.x as f64,
            (0.01, 10.0),
            0.01,
            2,
            None,
        ),
        Row::wide(button("view_reset", "Reset")),
    ];
    block("View", true, grid("view", rows))
}

fn atom_labels(v: &Visualizer) -> Value {
    let label = &v.settings.style.atom_label;
    let rows = vec![
        Row::labeled(
            "Show:",
            hbox(
                "labels_show",
                vec![
                    checkbox("labels_symbol", "Symbol", label.symbol_visible),
                    checkbox("labels_number", "Number", label.number_visible),
                ],
            ),
        )
        .narrow(),
        Row::slider("Size:", "labels_size", label.size as f64, (1.0, 100.0), 1.0, 0, None),
        Row::slider(
            "Offset:",
            "labels_offset",
            label.offset as f64,
            (0.01, 10.0),
            0.1,
            2,
            None,
        ),
        Row::labeled(
            "Toggle:",
            hbox(
                "labels_toggle",
                vec![
                    button("panel_toggle_all", "All"),
                    button("panel_toggle_selected", "Selected"),
                ],
            ),
        ),
    ];
    block("Atom labels", false, grid("labels", rows))
}

fn cubes_and_surfaces(v: &Visualizer) -> Value {
    let enabled = v
        .scene
        .volume_cube
        .as_ref()
        .is_some_and(|cube| !cube.is_empty_scalar_field());
    let mut color_2 = color("iso_color_2", v.panel.color_2, true);
    color_2["bind"]["enabled"] = json!({"when": "iso_inverse", "equals": "checked"});
    let tree = json!({
        "type": "tree",
        "id": "iso_tree",
        "headers": ["Isovalue", "Color", "Visible", "Delete"],
        "column_widths": [0, 24, 32, 24],
        "root_decorated": false,
        "selectable": false,
        "fixed_height": 125,
    });
    let items = json!([
        {"item": number("iso_value", v.panel.isovalue, (-1000.0, 1000.0), 0.01, 5), "row": 0, "column": 0, "align": "fill"},
        {"item": color("iso_color_1", v.panel.color_1, true), "row": 0, "column": 1, "align": "fill"},
        {"item": button("iso_add", "Add"), "row": 0, "column": 2, "align": "fill"},
        {"item": checkbox("iso_inverse", "Inverse", v.panel.inverse), "row": 1, "column": 0, "align": "fill"},
        {"item": color_2, "row": 1, "column": 1, "align": "fill"},
        {"item": tree, "row": 2, "column": 0, "column_span": 3, "align": "fill"},
    ]);
    let layout = json!({"type": "grid_layout", "id": "iso_grid", "items": items});
    let mut block = block("Cubes and surfaces", false, layout);
    block["enabled"] = json!(enabled);
    block["content"] = json!(tree_content(v));
    block
}

/// The operations that fill the tree of the isosurfaces.
fn tree_content(v: &Visualizer) -> Vec<Value> {
    let groups = v
        .scene
        .volume_cube
        .as_ref()
        .map(|cube| cube.isosurface_groups())
        .unwrap_or_default();
    if groups.is_empty() {
        return Vec::new();
    }
    let nodes: Vec<Value> = groups
        .iter()
        .map(|group| {
            let text = match group.surfaces.as_slice() {
                [only] if only.inverted => format!("{} (inverted)", group.value),
                [_] => format!("{} (original)", group.value),
                _ => group.value.to_string(),
            };
            let mut cells = vec![visibility_cell(group.id, group.visible), delete_cell(group.id)];
            let mut children = Vec::new();
            if let [only] = group.surfaces.as_slice() {
                cells.push(color_cell(only.id, only.color));
            } else {
                for surface in &group.surfaces {
                    children.push(json!({
                        "cells": [if surface.inverted { "inverted" } else { "original" }],
                        "widgets": [
                            color_cell(surface.id, surface.color),
                            visibility_cell(surface.id, surface.visible),
                            delete_cell(surface.id),
                        ],
                    }));
                }
            }
            json!({"cells": [text], "expanded": true, "children": children, "widgets": cells})
        })
        .collect();
    vec![json!({"op": "insert_nodes", "id": "iso_tree", "nodes": nodes})]
}

fn color_cell(id: u32, value: Color) -> Value {
    json!({"column": 1, "item": color(&format!("surface_color_{id}"), value, true)})
}

fn visibility_cell(id: u32, visible: bool) -> Value {
    let icon = if visible { "host:eye" } else { "host:square" };
    json!({"column": 2, "item": {
        "type": "button", "id": format!("surface_visible_{id}"), "icon": icon, "flat": true, "on_click": "click",
    }})
}

fn delete_cell(id: u32) -> Value {
    json!({"column": 3, "item": {
        "type": "button", "id": format!("surface_delete_{id}"), "icon": "host:delete", "flat": true,
        "on_click": "click",
    }})
}

/// Replaces the rows of the tree after a change of its groups.
pub(super) fn tree_changed(v: &Visualizer, rows_before: usize) -> Vec<Value> {
    let mut operations = Vec::new();
    if rows_before > 0 {
        operations.push(json!({"op": "remove_nodes", "id": "iso_tree", "index": 0, "count": rows_before}));
    }
    operations.extend(tree_content(v));
    operations
}

fn image(v: &Visualizer) -> Value {
    let state = &v.panel;
    let rows = vec![
        Row::slider(
            "Scale factor:",
            "image_scale",
            state.image_scale,
            (0.1, 20.0),
            1.0,
            1,
            None,
        ),
        Row::labeled(
            "Background color:",
            color("image_background", state.image_background, true),
        ),
        Row::labeled("Crop to content:", checkbox("image_crop", "", state.image_crop)),
        Row::labeled(
            "%i starts from:",
            json!({
                "type": "number_input_int", "id": "image_index", "value": state.image_index, "min_value": 1,
                "max_value": 100000, "on_change": "set",
            }),
        )
        .narrow(),
        Row::wide(json!({"type": "file_input", "id": "image_path", "text": state.image_path, "on_change": "set"})),
        Row::wide(button("image_save", "Save")),
    ];
    block("Image", false, grid("image", rows))
}

fn coordinate_axes(v: &Visualizer) -> Value {
    let axes = &v.scene.coordinate_axes;
    let shown = json!({"when": "axes_visible", "equals": "checked"});
    let enabled = |mut widget: Value| {
        widget["bind"]["enabled"] = shown.clone();
        widget
    };
    let rows = vec![
        Row::wide(hbox(
            "axes_flags_1",
            vec![
                checkbox("axes_visible", "Show", axes.visible),
                enabled(checkbox("axes_labels", "Labels", axes.labels_visible)),
            ],
        )),
        Row::wide(hbox(
            "axes_flags_2",
            vec![
                enabled(checkbox("axes_both", "Both directions", axes.both_directions)),
                enabled(checkbox("axes_center", "Center", !axes.use_origin)),
            ],
        )),
        Row::slider(
            "Length:",
            "axes_length",
            axes.length as f64,
            (0.5, 100.0),
            0.1,
            1,
            Some(2),
        )
        .enabled_by(&shown),
        Row::slider(
            "Thickness:",
            "axes_thickness",
            axes.thickness as f64,
            (0.03, 1.0),
            0.01,
            2,
            None,
        )
        .enabled_by(&shown),
        Row::slider(
            "Font size:",
            "axes_font_size",
            (axes.labels_size * 100.0).round() as f64,
            (16.0, 500.0),
            1.0,
            0,
            None,
        )
        .enabled_by(&shown),
        Row::wide(enabled(button("axes_adjust", "Adjust length"))),
    ];
    let mut lines = Vec::new();
    for (axis, (line, label, text)) in AXES.iter().zip([
        (axes.color_x, axes.label_color_x, &axes.label_x),
        (axes.color_y, axes.label_color_y, &axes.label_y),
        (axes.color_z, axes.label_color_z, &axes.label_z),
    ]) {
        lines.push(
            Row::labeled(
                &format!("Axis {}:", axis.to_uppercase()),
                hbox(
                    &format!("axes_{axis}"),
                    vec![
                        enabled(color(&format!("axes_{axis}_color"), line, true)),
                        enabled(color(&format!("axes_{axis}_label_color"), label, true)),
                        enabled(json!({
                            "type": "text_input", "id": format!("axes_{axis}_text"), "text": text, "on_edit": "set",
                        })),
                    ],
                ),
            )
            .enabled_by(&shown),
        );
    }
    // two grids: the labels of the lines do not widen the column of the sliders
    let layout = json!({"type": "vertical_layout", "id": "axes_layout", "items": [
        {"item": grid("axes", rows)},
        {"item": grid("axes_lines", lines)},
    ]});
    block("Coordinate axes", false, layout)
}

fn appearance(v: &Visualizer) -> Value {
    let background = v.settings.style.background_color;
    let line = |id: &str, text: &str, widget: Value| {
        json!({"type": "horizontal_layout", "id": id, "items": [
            {"item": {"type": "label", "id": format!("{id}_label"), "text": text}},
            {"item": widget},
            {"item": {"type": "space", "id": format!("{id}_end"), "stretch": true}},
        ]})
    };
    let rows = vec![
        Row::wide(line(
            "background_row",
            "Background color:",
            color(
                "background",
                Color::new(background.r, background.g, background.b, 1.0),
                false,
            ),
        )),
        Row::wide(line(
            "style_row",
            "Style:",
            json!({
                "type": "combo_box", "id": "style",
                "items": v.settings.style_names().iter().map(|name| json!({"value": name, "text": name})).collect::<Vec<_>>(),
                "current": v.settings.style.name, "on_change": "set",
            }),
        )),
    ];
    block("Appearance", false, grid("appearance", rows))
}

/// Set operations with the current values of the widgets, except the one the user is changing; the
/// rows of the tree are changed by operations of their own.
pub(super) fn values(v: &Visualizer, source: &str) -> Vec<Value> {
    let mut operations = Vec::new();
    for block in blocks(v).as_array().into_iter().flatten() {
        collect_values(&block["item"], source, &mut operations);
    }
    operations
}

/// The widgets of the View block, which follow the mouse and the keyboard.
pub(super) fn view_values(v: &Visualizer) -> Vec<Value> {
    let mut operations = Vec::new();
    collect_values(&view(v)["item"], "", &mut operations);
    operations
}

fn collect_values(item: &Value, source: &str, operations: &mut Vec<Value>) {
    let kind = item["type"].as_str().unwrap_or_default();
    if kind.ends_with("_layout") {
        for child in item["items"].as_array().into_iter().flatten() {
            collect_values(&child["item"], source, operations);
        }
        return;
    }
    if kind == "tree" || kind == "space" || item["id"] == source {
        return;
    }
    // A field that follows its slider gets everything from the slider: a patch would only interfere with the user.
    let has_event = item
        .as_object()
        .is_some_and(|object| object.keys().any(|name| name.starts_with("on_")));
    if !has_event && !item["bind"]["value"].is_null() {
        return;
    }
    // Conditions and templates follow by themselves.
    let follows = |name: &str| {
        let binding = &item["bind"][name];
        !binding.is_null() && binding["from"].is_null()
    };
    let props: serde_json::Map<String, Value> = item
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| !matches!(name.as_str(), "type" | "id" | "bind") && !name.starts_with("on_"))
        .filter(|(name, _)| !follows(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    operations.push(json!({"op": "set", "id": item["id"], "props": props}));
}

// --- the JSON of ui_dsl ----------------------------------------------------------------------------

fn block(title: &str, expanded: bool, item: Value) -> Value {
    json!({"title": title, "expanded": expanded, "item": item})
}

/// A row of a three-column grid: a label, a slider and its number field; a label and a widget; or a widget across
/// all the columns.
pub(super) struct Row {
    label: Option<Value>,
    item: Value,
    input: Option<Value>,
    narrow: bool,
}

impl Row {
    pub fn labeled(label: &str, item: Value) -> Self {
        let id = format!("{}_label", item["id"].as_str().unwrap_or_default());
        Row {
            label: Some(json!({"type": "label", "id": id, "text": label})),
            item,
            input: None,
            narrow: false,
        }
    }

    pub fn wide(item: Value) -> Self {
        Row {
            label: None,
            item,
            input: None,
            narrow: false,
        }
    }

    /// A slider and a number field that show one value. The event comes from the slider, whichever the user moves.
    /// The field shows `decimals` digits; the slider stops at `slider_decimals` digits, `decimals` if none.
    pub fn slider(
        label: &str,
        id: &str,
        value: f64,
        (min, max): (f64, f64),
        step: f64,
        decimals: u32,
        slider_decimals: Option<u32>,
    ) -> Self {
        let input_id = format!("{id}_input");
        let value = value.clamp(min, max);
        let mut row = Row::labeled(
            label,
            json!({
                "type": "slider", "id": id, "orientation": "horizontal", "value": value, "min_value": min,
                "max_value": max, "step": step, "decimals": slider_decimals.unwrap_or(decimals), "while_dragging": true,
                "on_change": "set", "bind": {"value": {"from": input_id}},
            }),
        );
        row.input = Some(json!({
            "type": "number_input_float", "id": input_id, "value": value, "min_value": min, "max_value": max,
            "step": step, "decimals": decimals, "bind": {"value": {"from": id}},
        }));
        row
    }

    /// The widget stays in the column of the sliders, not across the column of their fields.
    pub fn narrow(mut self) -> Self {
        self.narrow = true;
        self
    }

    pub fn label_tooltip(mut self, tooltip: &str) -> Self {
        if let Some(label) = self.label.as_mut() {
            label["tooltip"] = json!(tooltip);
        }
        self
    }

    /// The label, and the widgets of the row if it is not a layout, gray by the condition.
    pub fn enabled_by(mut self, condition: &Value) -> Self {
        if let Some(label) = self.label.as_mut() {
            label["bind"]["enabled"] = condition.clone();
        }
        if !self.item["type"].as_str().unwrap_or_default().ends_with("_layout") {
            self.item["bind"]["enabled"] = condition.clone();
        }
        if let Some(input) = self.input.as_mut() {
            input["bind"]["enabled"] = condition.clone();
        }
        self
    }
}

pub(super) fn grid(id: &str, rows: Vec<Row>) -> Value {
    let mut items = Vec::new();
    // without sliders there is no column for their fields
    let has_fields = rows.iter().any(|line| line.input.is_some());
    for (row, line) in rows.into_iter().enumerate() {
        let span = if !has_fields || line.narrow || line.input.is_some() {
            1
        } else {
            2
        };
        match line.label {
            Some(label) => {
                items.push(json!({"item": label, "row": row, "column": 0}));
                items.push(json!({"item": line.item, "row": row, "column": 1, "column_span": span, "align": "fill"}));
            }
            None => items.push(json!({"item": line.item, "row": row, "column": 0, "column_span": 3, "align": "fill"})),
        }
        if let Some(input) = line.input {
            items.push(json!({"item": input, "row": row, "column": 2, "align": "fill"}));
        }
    }
    json!({"type": "grid_layout", "id": format!("{id}_grid"), "items": items})
}

pub(super) fn hbox(id: &str, items: Vec<Value>) -> Value {
    let items: Vec<Value> = items
        .into_iter()
        .map(|item| json!({"item": item, "align": "fill"}))
        .collect();
    json!({"type": "horizontal_layout", "id": id, "items": items})
}

pub(super) fn checkbox(id: &str, text: &str, checked: bool) -> Value {
    json!({
        "type": "checkbox", "id": id, "text": text, "state": if checked { "checked" } else { "unchecked" },
        "on_change": "set",
    })
}

fn number(id: &str, value: f64, (min, max): (f64, f64), step: f64, decimals: u32) -> Value {
    json!({
        "type": "number_input_float", "id": id, "value": value, "min_value": min, "max_value": max,
        "step": step, "decimals": decimals, "on_change": "set",
    })
}

pub(super) fn color(id: &str, color: Color, alpha: bool) -> Value {
    let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    json!({
        "type": "color_picker", "id": id, "r": channel(color.r), "g": channel(color.g), "b": channel(color.b),
        "a": channel(color.a), "alpha": alpha, "on_change": "set",
    })
}

pub(super) fn as_color(value: &Value) -> Option<Color> {
    let channel = |name: &str| Some(value[name].as_f64()? as f32 / 255.0);
    Some(Color::new(channel("r")?, channel("g")?, channel("b")?, channel("a")?))
}

fn button(id: &str, text: &str) -> Value {
    json!({"type": "button", "id": id, "text": text, "on_click": "click"})
}

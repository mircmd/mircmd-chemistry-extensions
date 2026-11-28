// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! What the events of the control panel, the context menu and the dialogs do: `"<id>:<action>"` and a
//! payload with the value of the widget. As in the Python visualizer.

use serde_json::Value;

use super::{Visualizer, dialogs, panel, send_panel_patch};
use crate::calculations::Atoms;
use crate::core::Vec3;
use crate::mircmd::gpu::{node, ui};
use crate::scene;
use crate::shared_lib::periodic_table::get_element_by_symbol;
use crate::types::Color;

const ATOM_H: i32 = 1;

pub(super) async fn apply(v: &mut Visualizer, action: &str, payload: &Value) {
    let Some((id, kind)) = action.split_once(':') else {
        return;
    };
    // the widgets of a dialog are not in the panel, and the panel's values are not sent for them
    if id.starts_with("dialog_") || id.ends_with("_dialog") {
        dialog_action(v, id, kind, payload).await;
        return;
    }
    let groups_before = tree_rows(v);
    let mut operations = match apply_action(v, id, payload).await {
        Ok(operations) => operations,
        Err(error) => {
            ui::notify(0, &format!("Molecular Visualizer: {error}"));
            return;
        }
    };
    // a surface may go from a group, and the number of the groups stays
    if tree_rows(v) != groups_before || id.starts_with("surface_visible") || id.starts_with("surface_delete") {
        operations.extend(panel::tree_changed(v, groups_before));
    }
    operations.extend(panel::values(v, id));
    send_panel_patch(operations);
}

fn tree_rows(v: &Visualizer) -> usize {
    v.scene
        .volume_cube
        .as_ref()
        .map_or(0, |cube| cube.isosurface_groups().len())
}

async fn apply_action(v: &mut Visualizer, id: &str, payload: &Value) -> Result<Vec<Value>, String> {
    let value = &payload[id];
    let checked = value.as_str() == Some("checked");
    let number = value.as_f64();
    let rgba = panel::as_color(value);
    let previous = payload["previous"].as_f64().unwrap_or(0.0);
    let (device, settings) = (v.device.clone(), &mut v.settings);
    match id {
        // --- the View block ---
        "view_x" => v
            .scene
            .transform
            .rotate((number.ok_or("no angle")? - previous) as f32, 0.0, 0.0),
        "view_y" => v
            .scene
            .transform
            .rotate(0.0, (number.ok_or("no angle")? - previous) as f32, 0.0),
        "view_z" => v
            .scene
            .transform
            .rotate(0.0, 0.0, (number.ok_or("no angle")? - previous) as f32),
        "view_scale" => {
            let new = number.ok_or("no scale")?;
            if previous > 0.0 {
                let factor = (new / previous) as f32;
                v.scene.transform.scale(Vec3::new(factor, factor, factor));
            }
        }
        "view_reset" => {
            v.scene.transform.set_rotation(0.0, 0.0, 0.0);
            v.scene.transform.set_scale(Vec3::new(1.0, 1.0, 1.0));
        }
        // --- atom labels ---
        "labels_symbol" => {
            settings.style.atom_label.symbol_visible = checked;
            v.scene.set_atom_labels_symbol_visible(checked);
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_number" => {
            settings.style.atom_label.number_visible = checked;
            v.scene.set_atom_labels_number_visible(checked);
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_size" => {
            settings.style.atom_label.size = number.ok_or("no size")? as f32;
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_offset" => {
            settings.style.atom_label.offset = number.ok_or("no offset")? as f32;
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_show_all" | "labels_hide_all" => {
            let visible = id == "labels_show_all";
            settings.style.atom_label.label_visible = visible;
            v.scene.set_all_atom_labels_visible(visible);
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_show_selected" | "labels_hide_selected" => {
            v.scene.set_selected_atom_labels_visible(id == "labels_show_selected");
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_toggle_all" | "panel_toggle_all" => {
            settings.style.atom_label.label_visible = v.scene.toggle_all_atom_labels_visible();
            v.scene.update_atom_labels(&device, settings);
        }
        "labels_toggle_selected" | "panel_toggle_selected" => {
            v.scene.toggle_selected_atom_labels_visible();
            v.scene.update_atom_labels(&device, settings);
        }
        // --- bonds ---
        "bonds_add" => v.scene.edit_molecule(&device, settings, |m| m.add_bonds_for_selected()),
        "bonds_remove" => v
            .scene
            .edit_molecule(&device, settings, |m| m.remove_bonds_for_selected()),
        "bonds_toggle" => v
            .scene
            .edit_molecule(&device, settings, |m| m.toggle_bonds_for_selected()),
        "bonds_rebuild" => {
            v.scene
                .edit_molecule(&device, settings, |m| m.rebuild_bonds(m.geom_bond_tolerance));
        }
        "bonds_default" => {
            let tolerance = settings.style.geom_bond_tolerance;
            v.scene.edit_molecule(&device, settings, |m| m.rebuild_bonds(tolerance));
        }
        "bonds_dynamic" => {
            let tolerance = settings.style.geom_bond_tolerance;
            v.dialog.tolerance_before = v.scene.molecule.as_ref().map_or(tolerance, |m| m.geom_bond_tolerance);
            ui::dialog(&dialogs::build_bonds(tolerance).to_string());
        }
        // --- selection ---
        "select_all" => v.scene.edit_molecule(&device, settings, |m| m.select_all(true)),
        "select_none" => v.scene.edit_molecule(&device, settings, |m| m.select_all(false)),
        "select_toggle" => v.scene.edit_molecule(&device, settings, |m| m.toggle_select_all()),
        // --- calculations ---
        "calc_distance" => calculate(v, "Interatomic distance", |atoms| atoms.distance()),
        "calc_angle" => calculate(v, "Angle", |atoms| atoms.angle()),
        "calc_torsion" => calculate(v, "Torsion angle", |atoms| atoms.torsion()),
        "calc_oop" => calculate(v, "Out-of-plane angle", |atoms| atoms.out_of_plane()),
        "calc_auto" => calculate(v, "Auto geometrical parameter", |atoms| atoms.auto()),
        "calc_fragments" => match &v.scene.molecule {
            Some(molecule) => ui::notify(0, &molecule.calculation().all_parameters(molecule.bond_pairs())),
            None => ui::message_box(&dialogs::error("All parameters", "No molecules found!").to_string()),
        },
        // --- cloaking ---
        "cloak_selected" => v.scene.edit_molecule(&device, settings, |m| m.cloak(|a| a.selected)),
        "cloak_not_selected" => v.scene.edit_molecule(&device, settings, |m| m.cloak(|a| !a.selected)),
        "cloak_h" => v
            .scene
            .edit_molecule(&device, settings, |m| m.cloak(|a| a.atomic_number == ATOM_H)),
        "cloak_not_selected_h" => {
            v.scene.edit_molecule(&device, settings, |m| {
                m.cloak(|a| a.atomic_number == ATOM_H && !a.selected)
            });
        }
        "cloak_toggle_h" => v.scene.edit_molecule(&device, settings, |m| m.toggle_cloak_h()),
        "uncloak_all" => v.scene.edit_molecule(&device, settings, |m| m.uncloak_all()),
        "cloak_by_type" => ui::dialog(&dialogs::cloak_by_type().to_string()),
        // --- style and projection ---
        "style" => {
            settings.set_style(value.as_str().unwrap_or_default());
            v.scene.apply_style(&device, settings);
        }
        "style_next" => {
            if settings.set_next_style() {
                v.scene.apply_style(&device, settings);
            }
        }
        "style_prev" => {
            if settings.set_prev_style() {
                v.scene.apply_style(&device, settings);
            }
        }
        "toggle_projection" => v.scene.toggle_projection(),
        "background" => settings.style.background_color = rgba.ok_or("no color")?,
        // --- isosurfaces ---
        "iso_value" => v.panel.isovalue = number.ok_or("no isovalue")?,
        "iso_color_1" => v.panel.color_1 = rgba.ok_or("no color")?,
        "iso_color_2" => v.panel.color_2 = rgba.ok_or("no color")?,
        "iso_inverse" => v.panel.inverse = checked,
        "iso_add" => {
            let state = &v.panel;
            let (value, color_1, color_2, inverse) = (state.isovalue, state.color_1, state.color_2, state.inverse);
            if let Some(cube) = v.scene.volume_cube.as_mut() {
                cube.add_isosurface(&device, value, color_1, color_2, inverse)?;
            }
        }
        // --- the image ---
        "image_scale" => v.panel.image_scale = number.ok_or("no scale")?,
        "image_background" => v.panel.image_background = rgba.ok_or("no color")?,
        "image_crop" => v.panel.image_crop = checked,
        "image_index" => v.panel.image_index = number.ok_or("no number")? as u32,
        "image_path" => v.panel.image_path = value.as_str().unwrap_or_default().to_string(),
        "image_save" => {
            let scale = v.panel.image_scale;
            let width = (v.config.width as f64 * scale) as u32;
            let height = (v.config.height as f64 * scale) as u32;
            let instance = payload["instance_index"].as_u64().unwrap_or(0) as u32;
            let path = v
                .panel
                .image_path
                .replace("%n", &sanitize_filename(&node::full_name()))
                .replace("%i", &format!("{:06}", v.panel.image_index + instance));
            let (background, crop) = (v.panel.image_background, v.panel.image_crop);
            save_image(v, width, height, background, crop, &path).await;
        }
        "save_image" => {
            let name = node::full_name();
            let name = name.rsplit('/').next().unwrap_or_default();
            let path = format!("{}.png", sanitize_filename(name));
            let (width, height) = (v.config.width, v.config.height);
            v.dialog.image_ratio = width as f64 / height.max(1) as f64;
            let background = v.settings.style.background_color;
            let background = Color::new(background.r, background.g, background.b, 0.0);
            ui::dialog(&dialogs::save_image(width, height, background, &path).to_string());
        }
        // --- the coordinate axes ---
        "axes_visible" => v.scene.coordinate_axes.set_visible(checked),
        "axes_labels" => v.scene.coordinate_axes.set_labels_visible(checked),
        "axes_both" => v.scene.coordinate_axes.set_both_directions(checked),
        "axes_center" => v.scene.coordinate_axes.set_use_origin(!checked),
        "axes_length" => v.scene.coordinate_axes.set_length(number.ok_or("no length")? as f32),
        "axes_adjust" => adjust_axes_length(v),
        "axes_thickness" => v
            .scene
            .coordinate_axes
            .set_thickness(number.ok_or("no thickness")? as f32),
        "axes_font_size" => v
            .scene
            .coordinate_axes
            .set_labels_size(number.ok_or("no size")? as f32 / 100.0),
        _ => return other_action(v, id, value, rgba),
    }
    Ok(Vec::new())
}

/// The actions whose ids carry an axis or an isosurface.
fn other_action(v: &mut Visualizer, id: &str, value: &Value, rgba: Option<Color>) -> Result<Vec<Value>, String> {
    let axis = |suffix: &str| {
        ["x", "y", "z"]
            .into_iter()
            .find(|axis| id == format!("axes_{axis}_{suffix}"))
    };
    if let Some(axis) = axis("color") {
        v.scene.coordinate_axes.set_color(axis, rgba.ok_or("no color")?);
    } else if let Some(axis) = axis("label_color") {
        v.scene.coordinate_axes.set_label_color(axis, rgba.ok_or("no color")?);
    } else if let Some(axis) = axis("text") {
        v.scene
            .coordinate_axes
            .set_text(axis, value.as_str().unwrap_or_default().to_string());
    } else if let Some(surface) = id.strip_prefix("surface_color_").and_then(|n| n.parse().ok()) {
        if let Some(cube) = v.scene.volume_cube.as_mut() {
            cube.set_isosurface_color(&v.queue, surface, rgba.ok_or("no color")?);
        }
    } else if let Some(surface) = id.strip_prefix("surface_visible_").and_then(|n| n.parse().ok()) {
        if let Some(cube) = v.scene.volume_cube.as_mut() {
            let visible = !cube.isosurface_visible(surface);
            cube.set_isosurface_visible(surface, visible, true, visible);
        }
    } else if let Some(surface) = id.strip_prefix("surface_delete_").and_then(|n| n.parse().ok()) {
        if let Some(cube) = v.scene.volume_cube.as_mut() {
            cube.remove_isosurface(surface);
        }
    } else {
        return Err(format!("unknown action {id}"));
    }
    Ok(Vec::new())
}

async fn dialog_action(v: &mut Visualizer, id: &str, kind: &str, payload: &Value) {
    match (id, kind) {
        // the sizes stay proportional while the box is checked
        ("dialog_width" | "dialog_height", _) => {
            let value = payload[id].as_f64().unwrap_or(0.0);
            let other = if id == "dialog_width" {
                value / v.dialog.image_ratio
            } else {
                value * v.dialog.image_ratio
            };
            let target = if id == "dialog_width" {
                "dialog_height"
            } else {
                "dialog_width"
            };
            if payload["dialog_proportional"].as_str() == Some("checked") {
                let patch = serde_json::json!([{"op": "set", "id": target, "props": {"value": other as i64}}]);
                ui::dialog_patch(&patch.to_string());
            }
        }
        ("dialog_tolerance", _) => {
            let tolerance = payload[id].as_f64().unwrap_or(0.0);
            v.scene
                .edit_molecule(&v.device.clone(), &v.settings, |m| m.rebuild_bonds(tolerance));
        }
        ("bonds_dialog", "cancel") => {
            let tolerance = v.dialog.tolerance_before;
            v.scene
                .edit_molecule(&v.device.clone(), &v.settings, |m| m.rebuild_bonds(tolerance));
        }
        ("cloak_dialog", "ok") => {
            let symbol = payload["dialog_symbol"].as_str().unwrap_or_default();
            match get_element_by_symbol(symbol.trim()) {
                Some(element) => {
                    let number = element.atomic_number;
                    v.scene.edit_molecule(&v.device.clone(), &v.settings, |m| {
                        m.cloak(|a| a.atomic_number == number)
                    });
                }
                None => {
                    let error = dialogs::error("Cloak atoms by type", "Invalid element symbol!");
                    ui::message_box(&error.to_string());
                }
            }
        }
        ("save_dialog", "save") => {
            let width = payload["dialog_width"].as_u64().unwrap_or(1) as u32;
            let height = payload["dialog_height"].as_u64().unwrap_or(1) as u32;
            let crop = payload["dialog_crop"].as_str() == Some("checked");
            let background = panel::as_color(&payload["dialog_background"]).unwrap_or(Color::new(1.0, 1.0, 1.0, 0.0));
            let path = payload["dialog_file"].as_str().unwrap_or_default().to_string();
            save_image(v, width, height, background, crop, &path).await;
        }
        _ => {}
    }
}

fn calculate(v: &Visualizer, title: &str, calculation: impl Fn(&Atoms<'_>) -> Result<String, String>) {
    let result = match &v.scene.molecule {
        Some(molecule) => calculation(&molecule.calculation()),
        None => Err("No molecules found!".to_string()),
    };
    match result {
        Ok(text) => ui::notify(0, &text),
        Err(error) => ui::message_box(&dialogs::error(title, &error).to_string()),
    }
}

/// The length that shows the axes around the whole molecule.
pub(super) fn adjust_axes_length(v: &mut Visualizer) {
    let max = v.scene.max_coordinate();
    v.scene.coordinate_axes.set_length(max + 1.0);
}

async fn save_image(v: &mut Visualizer, width: u32, height: u32, background: Color, crop: bool, path: &str) {
    let pending = v.scene.submit_export(
        &v.device,
        &v.queue,
        &v.settings,
        &v.config,
        width,
        height,
        background,
        crop,
    );
    let result = match pending {
        Ok(pending) => scene::finish_export(pending).await,
        Err(error) => Err(error),
    };
    match result {
        Ok((width, height, rgba)) => ui::save_image(path, width, height, &rgba),
        Err(error) => {
            let text = format!("Cannot create image.\n{error}");
            ui::message_box(&dialogs::error("Error image rendering", &text).to_string());
        }
    }
}

/// The name of a node as a part of a file name, as in the Python visualizer.
fn sanitize_filename(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| if c == '.' || c == ' ' || c == '/' { '_' } else { c })
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

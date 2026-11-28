// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The context menu, which the host shows with Qt: the items as in the Python visualizer. A shortcut
//! is `Mod+<key>` (Cmd on macOS, Ctrl elsewhere) or a key, named as the host's `key` events name it.

use serde_json::{Value, json};

fn action(id: &str, text: &str, shortcut: &str, status_tip: &str) -> Value {
    json!({"type": "action", "id": id, "text": text, "shortcut": shortcut, "status_tip": status_tip})
}

fn separator() -> Value {
    json!({"type": "separator"})
}

fn submenu(text: &str, items: Vec<Value>) -> Value {
    json!({"type": "menu", "text": text, "items": items})
}

pub(super) fn items() -> Value {
    json!([
        submenu(
            "Atom labels",
            vec![
                action("labels_show_all", "Show all", "", "Show labels for all atoms"),
                action("labels_hide_all", "Hide all", "", "Hide labels for all atoms"),
                separator(),
                action(
                    "labels_show_selected",
                    "Show selected",
                    "",
                    "Show labels for selected atoms"
                ),
                action(
                    "labels_hide_selected",
                    "Hide selected",
                    "",
                    "Hide labels for selected atoms"
                ),
                separator(),
                action("labels_toggle_all", "Toggle all", "L", "Toggle labels for all atoms"),
                action(
                    "labels_toggle_selected",
                    "Toggle selected",
                    "Mod+L",
                    "Toggle labels for selected atoms"
                ),
            ],
        ),
        submenu(
            "Bonds",
            vec![
                action("bonds_add", "Add selected", "", "Add new bonds between selected atoms"),
                action(
                    "bonds_remove",
                    "Remove selected",
                    "",
                    "Remove existing bonds between selected atoms"
                ),
                action(
                    "bonds_toggle",
                    "Toggle selected",
                    "B",
                    "Add new or remove existing bonds between selected atoms"
                ),
                action(
                    "bonds_dynamic",
                    "Build dynamically...",
                    "",
                    "Build bonds in dynamic mode by adjusting settings"
                ),
                action(
                    "bonds_rebuild",
                    "Rebuild all",
                    "",
                    "Remove all current bonds and automatically create a new set of bonds",
                ),
                action(
                    "bonds_default",
                    "Rebuild default",
                    "",
                    "Rebuild bonds automatically using default settings"
                ),
            ],
        ),
        submenu(
            "Selection",
            vec![
                action("select_all", "Select all atoms", "", ""),
                action("select_none", "Unselect all atoms", "", ""),
                action("select_toggle", "Toggle all atoms", "Mod+A", ""),
            ],
        ),
        submenu(
            "Calculate",
            vec![
                action(
                    "calc_distance",
                    "Interatomic distance",
                    "",
                    "Distance between last two selected atoms a1-a2"
                ),
                action(
                    "calc_angle",
                    "Interatomic angle",
                    "",
                    "Angle between two lines formed by last three selected atoms a1-a2-a3",
                ),
                action(
                    "calc_torsion",
                    "Torsion angle",
                    "",
                    "Dihedral angle between two planes (a1-a2-a3) and (a2-a3-a4) defined on the basis of last four selected atoms",
                ),
                action(
                    "calc_oop",
                    "Out-of-plane angle",
                    "",
                    "Angle between the vector (a1-a2) and plane (a3-a2-a4) defined on the basis of last four selected atoms",
                ),
                action(
                    "calc_auto",
                    "Auto parameter",
                    "P",
                    "Interatomic distance, angle or torsion angle if two, three or four atoms are selected",
                ),
                action(
                    "calc_fragments",
                    "Selected fragments",
                    "",
                    "Calculate all geometric parameters for fragments with selected atoms",
                ),
            ],
        ),
        submenu(
            "Cloaking",
            vec![
                action("cloak_selected", "Cloak all selected", "", ""),
                action("cloak_not_selected", "Cloak all not selected", "", ""),
                action("cloak_h", "Cloak all H atoms", "", ""),
                action("cloak_not_selected_h", "Cloak not selected H atoms", "", ""),
                action("cloak_toggle_h", "Toggle all H atoms", "H", ""),
                action("cloak_by_type", "Cloak atoms by type...", "", ""),
                separator(),
                action("uncloak_all", "Uncloak all", "", ""),
            ],
        ),
        submenu(
            "Coordinates set",
            vec![
                action("coordinates_next", "Next", "Mod+ArrowRight", ""),
                action("coordinates_prev", "Previous", "Mod+ArrowLeft", ""),
            ],
        ),
        separator(),
        action("save_image", "Save image...", "S", ""),
        separator(),
        action("style_next", "Next style", "Mod+ArrowDown", ""),
        action("style_prev", "Previous style", "Mod+ArrowUp", ""),
        separator(),
        action("toggle_projection", "Toggle projection", "Mod+P", ""),
    ])
}

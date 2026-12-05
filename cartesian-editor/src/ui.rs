// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The editor's interface: an egui table drawn into the window's frame (see egui_program).
//!
//! Click selects a cell and its row (Shift extends, Ctrl/Cmd toggles rows); double-click, Enter,
//! F2 or typing edits the cell; Enter commits, Esc cancels; arrows and PgUp/PgDn move;
//! Delete/Backspace removes the selected rows; Ctrl/Cmd+C, X and V work in the text fields. The new
//! atom is typed in the bottom row.

use crate::editor::{Column, Draft, Editor, Host};
use egui::{Align, Align2, Color32, Event, Key, Layout, RichText, Sense, TextEdit};
use egui_extras::{Column as TableColumn, TableBuilder};
use mircmd_chemistry_data::atomic_coordinates;
use mircmd_extension_sdk::program::Window;
use mircmd_extension_sdk::NodeId;
use serde_json::Value;
use std::collections::BTreeSet;

const ROW_HEIGHT: f32 = 20.0;
const ERROR: Color32 = Color32::from_rgb(190, 40, 30);

/// The node being edited, through the window: its data is leased for each reading and read in
/// place, changes are requests to the host.
struct NodeHost<'a> {
    window: &'a mut Window,
    node: NodeId,
}

impl Host for NodeHost<'_> {
    fn read<R>(&self, read: impl FnOnce(&[u8]) -> R) -> Result<R, String> {
        Ok(read(&self.window.node_data(self.node)?))
    }

    fn write(&mut self, offset: usize, bytes: &[u8]) -> Result<(), String> {
        self.window.write(self.node, offset as u64, bytes)?;
        Ok(())
    }

    fn commit(&mut self, details: Value) -> Result<(), String> {
        self.window.commit(self.node, &details);
        Ok(())
    }

    fn replace(&mut self, bytes: Vec<u8>, details: Value) -> Result<(), String> {
        self.window.replace(self.node, &bytes, &details)?;
        Ok(())
    }
}

struct Edit {
    row: usize,
    column: Column,
    text: String,
    focused: bool,
}

pub struct Ui {
    pub editor: Editor,
    pub writable: bool,
    /// The node being edited. Its data are leased for each frame and each edit, never across a
    /// write: a lease lives while the window is borrowed.
    node: NodeId,
    cell: Option<(usize, Column)>,
    rows: BTreeSet<usize>,
    anchor: usize,
    edit: Option<Edit>,
    scroll_to: Option<usize>,
}

fn column_index(column: Column) -> usize {
    Column::ALL.iter().position(|&c| c == column).unwrap()
}

impl Ui {
    /// The interface for the root node of the window.
    pub fn open(window: &mut Window) -> Result<Self, String> {
        let node = window.tree().id;
        let editor = Editor::new(atoms(window, node)?);
        let cell = (editor.rows() > 0).then_some((0, Column::Symbol));
        Ok(Ui {
            editor,
            writable: window.writable(),
            node,
            cell,
            rows: BTreeSet::new(),
            anchor: 0,
            edit: None,
            scroll_to: None,
        })
    }

    pub fn node(&self) -> NodeId {
        self.node
    }

    /// Another window has changed the node: the rows follow its atoms.
    pub fn reload(&mut self, window: &mut Window) {
        match atoms(window, self.node) {
            Ok(atoms) => self.sync(atoms),
            Err(error) => self.editor.error = format!("Cannot read the atoms: {error}"),
        }
    }

    fn host(window: &mut Window, node: NodeId) -> NodeHost<'_> {
        NodeHost { window, node }
    }

    /// The row count follows the data.
    fn sync(&mut self, atoms: usize) {
        self.editor.sync(atoms);
        self.rows.retain(|&r| r < atoms);
        if self.cell.is_some_and(|(r, _)| r >= atoms) {
            self.cell = (atoms > 0).then_some((atoms - 1, Column::Symbol));
        }
        if self.edit.as_ref().is_some_and(|e| e.row >= atoms) {
            self.edit = None;
        }
    }

    fn report(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.editor.error = error;
        }
    }

    fn begin_edit(&mut self, window: &Window, row: usize, column: Column, text: Option<String>) {
        if !self.writable {
            self.editor.error = "The program may not change this object".into();
            return;
        }
        let text = match text {
            Some(text) => text,
            None => {
                let data = window.node_data(self.node);
                let view = data.as_deref().ok().and_then(|data| atomic_coordinates::view(data).ok());
                view.map(|view| self.editor.text(&view, row, column)).unwrap_or_default()
            }
        };
        self.cell = Some((row, column));
        self.edit = Some(Edit { row, column, text, focused: false });
    }

    fn select(&mut self, row: usize, column: Column, modifiers: egui::Modifiers) {
        if modifiers.shift {
            let (a, b) = (self.anchor.min(row), self.anchor.max(row));
            self.rows = (a..=b).collect();
        } else if modifiers.command {
            if !self.rows.insert(row) {
                self.rows.remove(&row);
            }
            self.anchor = row;
        } else {
            self.rows = [row].into();
            self.anchor = row;
        }
        self.cell = Some((row, column));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, window: &mut Window) {
        let atoms = match atoms(window, self.node) {
            Ok(atoms) => atoms,
            Err(error) => {
                ui.colored_label(ERROR, error);
                return;
            }
        };
        if atoms != self.editor.rows() {
            self.sync(atoms);
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // the number of decimals is set in the control panel
                ui.label(format!("{atoms} atoms"));
                if !self.writable {
                    ui.separator();
                    ui.label(RichText::new("read-only").weak());
                }
            });
            ui.add_space(2.0);
        });
        egui::Panel::bottom("new_atom").show(ui, |ui| {
            ui.add_space(4.0);
            self.new_atom(ui, window);
            if !self.editor.error.is_empty() {
                ui.colored_label(ERROR, &self.editor.error);
            }
            ui.add_space(2.0);
        });
        egui::CentralPanel::default_margins().show(ui, |ui| {
            self.keyboard(ui, window);
            self.table(ui, window);
        });
    }

    fn new_atom(&mut self, ui: &mut egui::Ui, window: &mut Window) {
        let mut submit = false;
        ui.add_enabled_ui(self.writable, |ui| {
            ui.horizontal(|ui| {
                ui.label("New atom");
                let field = |ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32, valid: bool| {
                    let edit = TextEdit::singleline(text).hint_text(hint).desired_width(width).font(egui::TextStyle::Monospace);
                    let edit = if valid { edit } else { edit.text_color(ERROR) };
                    let response = ui.add(edit);
                    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                };
                let draft = &mut self.editor.draft;
                let symbol_valid = draft.symbol.is_empty() || draft.symbol_valid();
                submit |= field(ui, &mut draft.symbol, "Symbol", 64.0, symbol_valid);
                for (i, hint) in ["X", "Y", "Z"].into_iter().enumerate() {
                    let valid = Draft::number_valid(&draft.xyz[i]);
                    submit |= field(ui, &mut draft.xyz[i], hint, 90.0, valid);
                }
                submit |= ui.add_enabled(draft.valid(), egui::Button::new("Add")).clicked();
            });
        });
        if submit && self.editor.draft.valid() {
            let result = self.editor.add(&mut Self::host(window, self.node));
            self.report(result);
            let last = self.editor.rows().saturating_sub(1);
            self.cell = Some((last, Column::Symbol));
            self.rows = [last].into();
            self.scroll_to = Some(last);
        }
    }

    /// Keys on the selected cell while no cell is being edited.
    fn keyboard(&mut self, ui: &egui::Ui, window: &mut Window) {
        if self.edit.is_some() || ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let Some((row, column)) = self.cell else { return };
        let rows = self.editor.rows() as isize;
        if rows == 0 {
            return;
        }
        let (mut r, mut c) = (row as isize, column_index(column) as isize);
        let mut start = None;
        let mut remove = false;
        ui.input(|i| {
            r += i.key_pressed(Key::ArrowDown) as isize - i.key_pressed(Key::ArrowUp) as isize;
            r += (i.key_pressed(Key::PageDown) as isize - i.key_pressed(Key::PageUp) as isize) * 20;
            c += i.key_pressed(Key::ArrowRight) as isize - i.key_pressed(Key::ArrowLeft) as isize;
            if i.key_pressed(Key::Enter) || i.key_pressed(Key::F2) {
                start = Some(None);
            }
            remove = i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace);
            // typing starts an edit with what was typed (fast typing can land in one frame)
            let text: String = i.events.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect();
            if !text.is_empty() && !text.chars().any(char::is_whitespace) {
                start = Some(Some(text));
            }
        });
        let (r, c) = (r.clamp(0, rows - 1) as usize, c.clamp(0, Column::ALL.len() as isize - 1) as usize);
        if (r, c) != (row, column_index(column)) {
            self.select(r, Column::ALL[c], egui::Modifiers::NONE);
            self.scroll_to = Some(r);
        }
        if remove && self.writable && !self.rows.is_empty() {
            let rows: Vec<usize> = self.rows.iter().copied().collect();
            let result = self.editor.remove(&mut Self::host(window, self.node), &rows);
            self.report(result);
            let first = rows[0].min(self.editor.rows().saturating_sub(1));
            self.rows = if self.editor.rows() > 0 { [first].into() } else { BTreeSet::new() };
            self.cell = (self.editor.rows() > 0).then_some((first, Column::ALL[c]));
        } else if let Some(text) = start {
            self.begin_edit(window, r, Column::ALL[c], text);
        }
    }

    fn table(&mut self, ui: &mut egui::Ui, window: &mut Window) {
        // the lease of this frame ends with the table: the edit below writes
        let Ok(data) = window.node_data(self.node) else { return };
        let Ok(view) = atomic_coordinates::view(&data) else { return };
        let modifiers = ui.input(|i| i.modifiers);
        let width = ui.available_width();
        // three equal coordinate columns in what the tag, symbol, spacing and scroll bar leave
        let spacing = ui.spacing().item_spacing.x;
        let number = ((width - 56.0 - 64.0 - 5.0 * spacing - ui.spacing().scroll.bar_width - 8.0) / 3.0).max(70.0);
        let mut builder = TableBuilder::new(ui)
            .striped(true)
            .sense(Sense::click())
            .auto_shrink(false)
            .cell_layout(Layout::right_to_left(Align::Center))
            .column(TableColumn::exact(56.0))
            .column(TableColumn::exact(64.0))
            .columns(TableColumn::exact(number), 3);
        if let Some(row) = self.scroll_to.take() {
            builder = builder.scroll_to_row(row, None);
        }
        let mut clicked = None;
        let mut double_clicked = None;
        let mut finished = None; // (commit, row, column, text)
        builder
            .header(ROW_HEIGHT + 4.0, |mut header| {
                for title in ["Tag", "Symbol", "X, Å", "Y, Å", "Z, Å"] {
                    header.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, self.editor.rows(), |mut row| {
                    let r = row.index();
                    row.set_selected(self.rows.contains(&r));
                    for column in Column::ALL {
                        let current = self.cell == Some((r, column));
                        let (_, response) = row.col(|ui| match self.edit.as_mut().filter(|e| (e.row, e.column) == (r, column)) {
                            Some(edit) => {
                                let response = ui.add(TextEdit::singleline(&mut edit.text)
                                    .desired_width(f32::INFINITY)
                                    .align(Align2::RIGHT_CENTER)
                                    .font(egui::TextStyle::Monospace));
                                if !edit.focused {
                                    response.request_focus();
                                    edit.focused = true;
                                } else if response.lost_focus() {
                                    let cancel = ui.input(|i| i.key_pressed(Key::Escape));
                                    finished = Some((!cancel, r, column, edit.text.clone()));
                                }
                            }
                            None => {
                                if current {
                                    let rect = ui.max_rect().expand2(egui::Vec2::new(2.0, 0.0));
                                    ui.painter().rect_stroke(rect, 2.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                                }
                                let text = self.editor.text(&view, r, column);
                                let text = if column == Column::Tag { RichText::new(text).weak() } else { RichText::new(text) };
                                // not selectable: clicks must reach the cell, not select the text
                                ui.add(egui::Label::new(text.monospace()).selectable(false));
                            }
                        });
                        if response.double_clicked() {
                            double_clicked = Some((r, column));
                        } else if response.clicked() {
                            clicked = Some((r, column));
                        }
                    }
                });
            });
        drop(data);

        if let Some((commit, row, column, text)) = finished {
            self.edit = None;
            if commit {
                let result = self.editor.edit(&mut Self::host(window, self.node), row, column, &text);
                self.report(result);
                if self.editor.error.is_empty() && row + 1 < self.editor.rows() {
                    self.select(row + 1, column, egui::Modifiers::NONE); // like a spreadsheet: Enter moves down
                    self.scroll_to = Some(row + 1);
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some((row, column)) = clicked {
            if self.edit.as_ref().is_some_and(|e| (e.row, e.column) != (row, column)) {
                self.edit = None;
            }
            self.select(row, column, modifiers);
        }
        if let Some((row, column)) = double_clicked {
            self.select(row, column, egui::Modifiers::NONE);
            self.begin_edit(window, row, column, None);
        }
    }
}

/// The number of atoms of the node, from a lease that ends here.
fn atoms(window: &Window, node: NodeId) -> Result<usize, String> {
    Ok(atomic_coordinates::view(&window.node_data(node)?)?.len())
}

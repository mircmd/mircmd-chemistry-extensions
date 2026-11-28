use crate::wgpu;
use serde_json::Value;

use crate::calculations::Atoms;
use crate::shared_lib::periodic_table::get_element_by_number;
use crate::shared_lib::types::AtomicCoordinates;

use super::atom::{Atom, AtomInfo};
use super::bond::Bond;
use super::bonds;
use super::config::Config;
use super::core::char_instance_data::create_char_instance_buffer;
use super::core::instance_data::create_instance_buffer;
use super::core::{CharInstanceData, InstanceBuffer, InstanceData, Mat4, Vec3, mesh_objects};
use super::types::Color;
use super::utils::id_to_color;
use super::vertex_buffer::VertexBuffer;

pub struct Molecule {
    data: AtomicCoordinates,

    cube_vb: VertexBuffer,

    atoms: Vec<Atom>,
    bonds: Vec<Bond>,

    pub center: Vec3<f32>,

    pub radius: f32,
    pub transform: Mat4<f32>,
    pub atoms_instance_buffer: InstanceBuffer,
    pub atom_labels_instance_buffer: InstanceBuffer,
    pub atom_selections_instance_buffer: InstanceBuffer,
    pub bonds_instance_buffer: InstanceBuffer,

    highlighted_atom: usize, // atom (index starts from 1) under cursor, 0 = no atoms under cursor
    // the bonds of the molecule, built automatically or edited by the user; atom indices
    bond_pairs: Vec<(usize, usize)>,
    pub geom_bond_tolerance: f64,
    selection_clock: u64,
}

impl Molecule {
    pub fn new(
        device: &wgpu::Device,
        config: &Config,
        atomic_coordinates: AtomicCoordinates,
        font_atlas: &super::core::FontAtlas,
    ) -> Result<Self, String> {
        let mut radius: f32 = 0.0;
        let num_atoms = atomic_coordinates.atomic_num.len();

        let x = atomic_coordinates.x.iter().sum::<f64>();
        let y = atomic_coordinates.y.iter().sum::<f64>();
        let z = atomic_coordinates.z.iter().sum::<f64>();

        let center = Vec3::new(
            x as f32 / num_atoms as f32,
            y as f32 / num_atoms as f32,
            z as f32 / num_atoms as f32,
        );

        let mut transform = Mat4::new();
        transform.translate(-center);

        let mut atoms = Vec::new();
        let atoms_style = &config.style.atoms;
        for i in 0..num_atoms {
            let atom = atoms_style.get(&atomic_coordinates.atomic_num[i]).ok_or(format!(
                "Atom not found for atomic number: {}",
                atomic_coordinates.atomic_num[i]
            ))?;
            let atom_radius = config
                .style
                .atom_radius(atomic_coordinates.atomic_num[i])
                .unwrap_or(atom.radius);

            let position = Vec3::new(
                atomic_coordinates.x[i] as f32,
                atomic_coordinates.y[i] as f32,
                atomic_coordinates.z[i] as f32,
            );

            radius = radius.max((position - center).length_squared() + atom_radius);

            atoms.push(Atom::new(
                (i + 1) as i32,
                atomic_coordinates.atomic_num[i],
                position,
                atom_radius,
                atom.color,
                id_to_color(i + 1),
                config.style.selected_atom.color,
                config.style.selected_atom.scale_factor,
                config.style.atom_label.label_visible,
                config.style.atom_label.symbol_visible,
                config.style.atom_label.number_visible,
            ));
        }

        let bond_pairs = bonds::build(&atomic_coordinates, config.style.geom_bond_tolerance)
            .into_iter()
            .map(|bond| (bond.atom_index_1, bond.atom_index_2))
            .collect();

        let empty_atoms = create_instance_buffer(&Vec::new(), device, "Atoms Instance Buffer");
        let empty_labels = create_char_instance_buffer(&Vec::new(), device, "Atom Labels Instance Buffer");
        let empty_selections = create_instance_buffer(&Vec::new(), device, "Spheres Instance Buffer");
        let empty_bonds = create_instance_buffer(&Vec::new(), device, "Bonds Instance Buffer");
        let mut molecule = Self {
            data: atomic_coordinates,
            cube_vb: VertexBuffer::new(device, &mesh_objects::cube::create(2.0)),
            atoms_instance_buffer: InstanceBuffer::new(empty_atoms, 0),
            atom_labels_instance_buffer: InstanceBuffer::new(empty_labels, 0),
            atom_selections_instance_buffer: InstanceBuffer::new(empty_selections, 0),
            bonds_instance_buffer: InstanceBuffer::new(empty_bonds, 0),
            atoms,
            bonds: Vec::new(),
            center,
            radius: radius.sqrt(),
            transform,
            highlighted_atom: 0,
            bond_pairs,
            geom_bond_tolerance: config.style.geom_bond_tolerance,
            selection_clock: 0,
        };
        molecule.refresh(device, font_atlas, config);
        Ok(molecule)
    }

    fn create_atoms_instance_buffers(
        atoms: &Vec<Atom>,
        device: &wgpu::Device,
        font_atlas: &super::core::FontAtlas,
        config: &Config,
    ) -> (wgpu::Buffer, usize, wgpu::Buffer, usize, wgpu::Buffer, usize) {
        let mut atoms_data: Vec<InstanceData> = Vec::new();
        let mut atom_labels_data: Vec<CharInstanceData> = Vec::new();
        let mut spheres_data: Vec<InstanceData> = Vec::new();
        for atom in atoms {
            if atom.visible {
                atoms_data.push(atom.get_instance_data(false));
                if atom.selected {
                    spheres_data.push(atom.get_instance_data(true));
                }
                if atom.highlighted {
                    // the hint: symbol and number of the atom under the cursor, a little larger
                    let hint = atom.get_hint_instance_data(
                        config.style.atom_label.color,
                        config.style.atom_label.size * 1.25 / 100.0,
                        config.style.atom_label.offset,
                        font_atlas,
                    );
                    atom_labels_data.extend(hint.into_iter().map(|(_, data)| data));
                } else if atom.label_visible && (atom.symbol_visible || atom.number_visible) {
                    let labels = atom.get_label_instance_data(
                        config.style.atom_label.color,
                        config.style.atom_label.size / 100.0, // convert to angstroms
                        config.style.atom_label.offset,
                        font_atlas,
                    );
                    for (_, data) in labels {
                        atom_labels_data.push(data);
                    }
                }
            }
        }

        let atom_labels_instance_count = atom_labels_data.len();
        let atom_labels_instance_buffer =
            create_char_instance_buffer(&atom_labels_data, device, "Atom Labels Instance Buffer");

        (
            create_instance_buffer(&atoms_data, device, "Atoms Instance Buffer"),
            atoms_data.len(),
            atom_labels_instance_buffer,
            atom_labels_instance_count,
            create_instance_buffer(&spheres_data, device, "Spheres Instance Buffer"),
            spheres_data.len(),
        )
    }

    fn create_bonds_instance_buffer(bonds: &Vec<Bond>, device: &wgpu::Device) -> wgpu::Buffer {
        create_instance_buffer(
            &bonds
                .iter()
                .filter(|item| item.visible)
                .map(|item| item.get_instance_data())
                .collect(),
            device,
            "Bonds Instance Buffer",
        )
    }

    /// Returns (atom_info, needs_render)
    pub fn highlight_atom(
        &mut self,
        index: usize,
        device: &wgpu::Device,
        font_atlas: &super::core::FontAtlas,
        config: &Config,
    ) -> (Option<AtomInfo>, bool) {
        if index == 0 || index > self.atoms.len() {
            // No atom under cursor - clear highlight if any
            if self.highlighted_atom > 0 {
                self.atoms[self.highlighted_atom - 1].highlighted = false;
                self.highlighted_atom = 0;
                self.refresh_atoms(device, font_atlas, config);
                return (None, true);
            }
            return (None, false);
        }

        // Same atom already highlighted - return info without updating buffer
        if self.highlighted_atom == index {
            let element = match get_element_by_number(self.atoms[index - 1].atomic_number) {
                Some(e) => e,
                None => return (None, false),
            };
            return (Some(AtomInfo::new(element.symbol.to_string(), index)), false);
        }

        let element = match get_element_by_number(self.atoms[index - 1].atomic_number) {
            Some(e) => e,
            None => return (None, false),
        };

        // Reset previous highlighted atom
        if self.highlighted_atom > 0 {
            self.atoms[self.highlighted_atom - 1].highlighted = false;
        }

        // Set new highlighted atom
        self.atoms[index - 1].highlighted = true;
        self.highlighted_atom = index;
        self.refresh_atoms(device, font_atlas, config);
        (Some(AtomInfo::new(element.symbol.to_string(), index)), true)
    }

    pub fn toggle_atom_selection(
        &mut self,
        index: usize,
        device: &wgpu::Device,
        font_atlas: &super::core::FontAtlas,
        config: &Config,
    ) -> bool {
        if index == 0 || index > self.atoms.len() {
            // No atom under cursor - clear highlight if any
            return false;
        }

        let selected = !self.atoms[index - 1].selected;
        self.set_selected(index - 1, selected);
        self.refresh_atoms(device, font_atlas, config);
        true
    }

    pub fn apply_style(&mut self, device: &wgpu::Device, font_atlas: &super::core::FontAtlas, config: &Config) {
        self.apply_atoms_style(config);
        self.refresh(device, font_atlas, config);
    }

    fn apply_atoms_style(&mut self, config: &Config) {
        for atom in &mut self.atoms {
            if let Some(def) = config.style.atoms.get(&atom.atomic_number) {
                atom.color = def.color;
                atom.radius = config.style.atom_radius(atom.atomic_number).unwrap_or(def.radius);
            }
            atom.bounding_sphere_color = config.style.selected_atom.color;
            atom.bounding_sphere_scale_factor = config.style.selected_atom.scale_factor;
        }
    }

    fn refresh_atoms(&mut self, device: &wgpu::Device, font_atlas: &super::core::FontAtlas, config: &Config) {
        let (atoms, atom_count, labels, label_count, selections, selected_count) =
            Self::create_atoms_instance_buffers(&self.atoms, device, font_atlas, config);
        self.atoms_instance_buffer = InstanceBuffer::new(atoms, atom_count);
        self.atom_labels_instance_buffer = InstanceBuffer::new(labels, label_count);
        self.atom_selections_instance_buffer = InstanceBuffer::new(selections, selected_count);
    }

    /// Builds what is drawn from the state of the atoms and the bonds; after any change of them.
    pub fn refresh(&mut self, device: &wgpu::Device, font_atlas: &super::core::FontAtlas, config: &Config) {
        let bond_thickness = config.style.bond.thickness;
        let mut bonds = Vec::new();
        for &(index_1, index_2) in &self.bond_pairs {
            let (atom_1, atom_2) = (&self.atoms[index_1], &self.atoms[index_2]);
            // a bond of a cloaked atom is not drawn
            if !atom_1.visible || !atom_2.visible {
                continue;
            }
            for item in get_bonds(
                atom_1.position,
                atom_1.radius,
                atom_1.color,
                atom_2.position,
                atom_2.radius,
                atom_2.color,
            ) {
                bonds.push(Bond::new(item.0, item.1, bond_thickness, item.2, item.3));
            }
        }
        self.bonds = bonds;
        self.refresh_atoms(device, font_atlas, config);
        self.bonds_instance_buffer = InstanceBuffer::new(
            Self::create_bonds_instance_buffer(&self.bonds, device),
            self.bonds.len(),
        );
    }

    // --- selection -----------------------------------------------------------------------------------
    fn set_selected(&mut self, index: usize, value: bool) {
        self.selection_clock += 1;
        self.atoms[index].selected = value;
        self.atoms[index].selection_order = self.selection_clock;
    }

    /// The selected atoms in the order of selection.
    fn selected(&self) -> Vec<usize> {
        let mut selected: Vec<usize> = (0..self.atoms.len()).filter(|&i| self.atoms[i].selected).collect();
        selected.sort_by_key(|&i| self.atoms[i].selection_order);
        selected
    }

    pub fn select_all(&mut self, value: bool) {
        (0..self.atoms.len()).for_each(|i| self.set_selected(i, value));
    }

    pub fn toggle_select_all(&mut self) {
        let any_selected = self.atoms.iter().any(|atom| atom.selected);
        self.select_all(!any_selected);
    }

    // --- cloaking ------------------------------------------------------------------------------------
    pub fn cloak(&mut self, condition: impl Fn(&Atom) -> bool) {
        for atom in self.atoms.iter_mut().filter(|atom| condition(atom)) {
            atom.visible = false;
        }
    }

    pub fn toggle_cloak_h(&mut self) {
        for atom in self.atoms.iter_mut().filter(|atom| atom.atomic_number == 1) {
            atom.visible = !atom.visible;
        }
    }

    pub fn uncloak_all(&mut self) {
        self.atoms.iter_mut().for_each(|atom| atom.visible = true);
    }

    // --- bonds ---------------------------------------------------------------------------------------
    fn selected_pairs(&self) -> Vec<(usize, usize)> {
        let selected: Vec<usize> = (0..self.atoms.len()).filter(|&i| self.atoms[i].selected).collect();
        let mut pairs = Vec::new();
        for (n, &a) in selected.iter().enumerate() {
            pairs.extend(selected[n + 1..].iter().map(|&b| (a, b)));
        }
        pairs
    }

    fn bond_position(&self, a: usize, b: usize) -> Option<usize> {
        self.bond_pairs
            .iter()
            .position(|&pair| pair == (a, b) || pair == (b, a))
    }

    pub fn add_bonds_for_selected(&mut self) {
        for (a, b) in self.selected_pairs() {
            if self.bond_position(a, b).is_none() {
                self.bond_pairs.push((a, b));
            }
        }
    }

    pub fn remove_bonds_for_selected(&mut self) {
        for (a, b) in self.selected_pairs() {
            if let Some(position) = self.bond_position(a, b) {
                self.bond_pairs.remove(position);
            }
        }
    }

    pub fn toggle_bonds_for_selected(&mut self) {
        for (a, b) in self.selected_pairs() {
            match self.bond_position(a, b) {
                Some(position) => {
                    self.bond_pairs.remove(position);
                }
                None => self.bond_pairs.push((a, b)),
            }
        }
    }

    /// Removes all the bonds and builds them automatically with the tolerance.
    pub fn rebuild_bonds(&mut self, tolerance: f64) {
        self.geom_bond_tolerance = tolerance;
        self.bond_pairs = bonds::build(&self.data, tolerance)
            .into_iter()
            .map(|bond| (bond.atom_index_1, bond.atom_index_2))
            .collect();
    }

    // --- calculations --------------------------------------------------------------------------------
    pub fn calculation(&self) -> Atoms<'_> {
        Atoms {
            data: &self.data,
            selected: self.selected(),
        }
    }

    pub fn bond_pairs(&self) -> &[(usize, usize)] {
        &self.bond_pairs
    }

    // --- changes of the node -------------------------------------------------------------------------
    /// Applies changes made by other windows and keeps what the user did here (selection, cloaking,
    /// labels, edited bonds), as far as the atoms stay. `changes`: JSON objects of the changing program,
    /// empty if a change is not known; those not understood rebuild the bonds and add new atoms.
    pub fn update(
        &mut self,
        data: AtomicCoordinates,
        changes: &[String],
        device: &wgpu::Device,
        font_atlas: &super::core::FontAtlas,
        config: &Config,
    ) -> Result<(), String> {
        let mut rebuild = false;
        for change in changes {
            let change: Value = serde_json::from_str(change).unwrap_or(Value::Null);
            match change["action"].as_str() {
                Some("remove_atoms") => {
                    let mut indices: Vec<usize> = change["indices"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|index| index.as_u64().map(|index| index as usize))
                        .collect();
                    indices.sort_unstable();
                    indices.dedup();
                    self.remove_atoms(&indices);
                }
                Some("swap_atoms_indices") => {
                    if let (Some(a), Some(b)) = (change["index_1"].as_u64(), change["index_2"].as_u64()) {
                        self.swap_atoms(a as usize, b as usize);
                    }
                }
                _ => rebuild = true,
            }
        }

        let previous_count = self.atoms.len();
        self.data = data;
        self.sync_atoms(config)?;
        let count_changed = previous_count != self.atoms.len() || changes.iter().any(|c| c.contains("remove_atoms"));
        if count_changed {
            self.recenter();
        }
        if rebuild {
            self.rebuild_bonds(self.geom_bond_tolerance);
        }
        self.refresh(device, font_atlas, config);
        Ok(())
    }

    fn remove_atoms(&mut self, indices: &[usize]) {
        // from the end: the indices stay valid
        for &index in indices.iter().rev() {
            if index >= self.atoms.len() {
                continue;
            }
            self.atoms.remove(index);
            self.bond_pairs.retain(|&(a, b)| a != index && b != index);
            for (a, b) in &mut self.bond_pairs {
                *a -= (*a > index) as usize;
                *b -= (*b > index) as usize;
            }
        }
        self.highlighted_atom = 0;
        self.atoms.iter_mut().for_each(|atom| atom.highlighted = false);
    }

    fn swap_atoms(&mut self, index_1: usize, index_2: usize) {
        if index_1 >= self.atoms.len() || index_2 >= self.atoms.len() {
            return;
        }
        self.atoms.swap(index_1, index_2);
        let swapped = |i: usize| {
            if i == index_1 {
                index_2
            } else if i == index_2 {
                index_1
            } else {
                i
            }
        };
        for (a, b) in &mut self.bond_pairs {
            (*a, *b) = (swapped(*a), swapped(*b));
        }
    }

    /// Brings the atoms to the data, by index: numbers, elements, positions; new atoms are added.
    fn sync_atoms(&mut self, config: &Config) -> Result<(), String> {
        let count = self.data.atomic_num.len();
        self.atoms.truncate(count);
        self.bond_pairs.retain(|&(a, b)| a < count && b < count);
        for i in 0..count {
            let atomic_number = self.data.atomic_num[i];
            let style = config
                .style
                .atoms
                .get(&atomic_number)
                .ok_or(format!("Atom not found for atomic number: {atomic_number}"))?;
            let radius = config.style.atom_radius(atomic_number).unwrap_or(style.radius);
            let position = Vec3::new(self.data.x[i] as f32, self.data.y[i] as f32, self.data.z[i] as f32);
            if i == self.atoms.len() {
                self.atoms.push(Atom::new(
                    (i + 1) as i32,
                    atomic_number,
                    position,
                    radius,
                    style.color,
                    id_to_color(i + 1),
                    config.style.selected_atom.color,
                    config.style.selected_atom.scale_factor,
                    config.style.atom_label.label_visible,
                    config.style.atom_label.symbol_visible,
                    config.style.atom_label.number_visible,
                ));
            }
            let atom = &mut self.atoms[i];
            atom.number = (i + 1) as i32;
            atom.picking_color = id_to_color(i + 1);
            atom.atomic_number = atomic_number;
            atom.position = position;
            atom.radius = radius;
            atom.color = style.color;
        }
        Ok(())
    }

    fn recenter(&mut self) {
        let count = self.data.x.len().max(1) as f32;
        self.center = Vec3::new(
            self.data.x.iter().sum::<f64>() as f32 / count,
            self.data.y.iter().sum::<f64>() as f32 / count,
            self.data.z.iter().sum::<f64>() as f32 / count,
        );
        self.transform = Mat4::new();
        self.transform.translate(-self.center);
    }

    pub fn max_coordinate(&self) -> f32 {
        self.atoms.iter().fold(0.0_f32, |acc, atom| {
            acc.max(atom.position.x.abs())
                .max(atom.position.y.abs())
                .max(atom.position.z.abs())
        })
    }

    pub fn set_atom_labels_symbol_visible(&mut self, value: bool) {
        for atom in &mut self.atoms {
            atom.symbol_visible = value;
        }
    }

    pub fn set_atom_labels_number_visible(&mut self, value: bool) {
        for atom in &mut self.atoms {
            atom.number_visible = value;
        }
    }

    pub fn set_all_atom_labels_visible(&mut self, value: bool) {
        for atom in &mut self.atoms {
            atom.label_visible = value;
        }
    }

    pub fn set_selected_atom_labels_visible(&mut self, value: bool) {
        for atom in self.atoms.iter_mut().filter(|atom| atom.selected) {
            atom.label_visible = value;
        }
    }

    pub fn toggle_all_atom_labels_visible(&mut self) -> bool {
        let next = !self.atoms.iter().all(|atom| atom.label_visible);
        self.atoms.iter_mut().for_each(|atom| atom.label_visible = next);
        next
    }

    pub fn toggle_selected_atom_labels_visible(&mut self) {
        let next = !self
            .atoms
            .iter()
            .filter(|atom| atom.selected)
            .all(|atom| atom.label_visible);
        self.set_selected_atom_labels_visible(next);
    }

    pub fn update_atom_labels(&mut self, device: &wgpu::Device, font_atlas: &super::core::FontAtlas, config: &Config) {
        let (count, buffer) = Self::create_atom_labels_instance_buffers(&self.atoms, device, font_atlas, config);
        self.atom_labels_instance_buffer = InstanceBuffer::new(buffer, count);
    }

    fn create_atom_labels_instance_buffers(
        atoms: &Vec<Atom>,
        device: &wgpu::Device,
        font_atlas: &super::core::FontAtlas,
        config: &Config,
    ) -> (usize, wgpu::Buffer) {
        let mut atom_labels_data: Vec<CharInstanceData> = Vec::new();
        for atom in atoms {
            if atom.visible && atom.highlighted {
                // the hint: symbol and number of the atom under the cursor, a little larger
                let hint = atom.get_hint_instance_data(
                    config.style.atom_label.color,
                    config.style.atom_label.size * 1.25 / 100.0,
                    config.style.atom_label.offset,
                    font_atlas,
                );
                atom_labels_data.extend(hint.into_iter().map(|(_, data)| data));
            } else if atom.visible && atom.label_visible && (atom.symbol_visible || atom.number_visible) {
                let labels = atom.get_label_instance_data(
                    config.style.atom_label.color,
                    config.style.atom_label.size / 100.0, // convert to angstroms
                    config.style.atom_label.offset,
                    font_atlas,
                );
                for (_, data) in labels {
                    atom_labels_data.push(data);
                }
            }
        }

        (
            atom_labels_data.len(),
            create_char_instance_buffer(&atom_labels_data, device, "Atom Labels Instance Buffer"),
        )
    }

    pub fn render_atoms_and_bonds(&self, render_pass: &mut wgpu::RenderPass) {
        render_pass.set_vertex_buffer(0, self.cube_vb.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.cube_vb.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        // Render atoms (opaque)
        if self.atoms_instance_buffer.count > 0 {
            render_pass.set_vertex_buffer(1, self.atoms_instance_buffer.buffer.slice(..));
            render_pass.draw_indexed(
                0..self.cube_vb.num_indices,
                0,
                0..self.atoms_instance_buffer.count as u32,
            );
        }

        // Render bonds (opaque)
        if self.bonds_instance_buffer.count > 0 {
            render_pass.set_vertex_buffer(1, self.bonds_instance_buffer.buffer.slice(..));
            render_pass.draw_indexed(
                0..self.cube_vb.num_indices,
                0,
                0..self.bonds_instance_buffer.count as u32,
            );
        }
    }

    pub fn render_bounding_spheres(&self, render_pass: &mut wgpu::RenderPass) {
        // Render bounding spheres
        if self.atom_selections_instance_buffer.count > 0 {
            render_pass.set_vertex_buffer(0, self.cube_vb.vertex_buffer.slice(..));
            render_pass.set_index_buffer(self.cube_vb.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.set_vertex_buffer(1, self.atom_selections_instance_buffer.buffer.slice(..));
            render_pass.draw_indexed(
                0..self.cube_vb.num_indices,
                0,
                0..self.atom_selections_instance_buffer.count as u32,
            );
        }
    }

    pub fn render_labels(&self, render_pass: &mut wgpu::RenderPass, rect_vb: &VertexBuffer) {
        if self.atom_labels_instance_buffer.count > 0 {
            render_pass.set_vertex_buffer(1, self.atom_labels_instance_buffer.buffer.slice(..));
            render_pass.draw_indexed(
                0..rect_vb.num_indices,
                0,
                0..self.atom_labels_instance_buffer.count as u32,
            );
        }
    }

    pub fn render_picking_frame(&self, render_pass: &mut wgpu::RenderPass) {
        render_pass.set_vertex_buffer(0, self.cube_vb.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.cube_vb.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        // Render atoms only (bonds don't have picking IDs)
        render_pass.set_vertex_buffer(1, self.atoms_instance_buffer.buffer.slice(..));
        render_pass.draw_indexed(
            0..self.cube_vb.num_indices,
            0,
            0..self.atoms_instance_buffer.count as u32,
        );
    }
}

fn get_bonds(
    pos_1: Vec3<f32>,
    radius_1: f32,
    color_1: Color,
    pos_2: Vec3<f32>,
    radius_2: f32,
    color_2: Color,
) -> Vec<(Vec3<f32>, Vec3<f32>, f32, Color)> {
    let direction = (pos_2 - pos_1).normalized();
    let length = (pos_2 - pos_1).length();
    let mid_length = (length - radius_1 - radius_2) / 2.0;

    // position, direction, length, radius, color
    let mut bonds = Vec::new();

    if mid_length > 0.0 {
        let length_1 = radius_1 + mid_length;
        let length_2 = radius_2 + mid_length;
        bonds.push((pos_1, direction, length_1, color_1));
        bonds.push((pos_1 + direction * length_1, direction, length_2, color_2));
    }

    let mut result = Vec::new();
    for bond in bonds {
        let (pos, direction, l, color) = bond;
        let length = l / 2.0;

        result.push((pos + direction * length, direction, length, color));
    }
    result
}

// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Editing of atomic coordinates, independent of the interface.
//!
//! The coordinates are never copied into the editor: they are read in place from the node's data
//! (shared memory mapped read-only). An edit is a request to the host: a changed value is written
//! in place (`write` + `commit`), a removed or added atom replaces the data (`replace`). The details
//! sent with a change let other programs update incrementally (the Molecular Visualizer does).

use crate::elements;
use mircmd_chemistry_data::atomic_coordinates::{self, Layout, View};
use serde::Deserialize;
use serde_json::{Value, json};
use std::ops::RangeInclusive;

pub const CONFIG_SCHEMA: &str = include_str!("config.schema.json");
pub const DECIMALS: RangeInclusive<usize> = 1..=15;

/// The node being edited, as the host provides it.
pub trait Host {
    fn data(&self) -> &[u8];
    fn write(&mut self, offset: usize, bytes: &[u8]) -> Result<(), String>;
    fn commit(&mut self, details: Value) -> Result<(), String>;
    fn replace(&mut self, bytes: Vec<u8>, details: Value) -> Result<(), String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Tag,
    Symbol,
    X,
    Y,
    Z,
}

impl Column {
    pub const ALL: [Column; 5] = [Column::Tag, Column::Symbol, Column::X, Column::Y, Column::Z];

    fn axis(self) -> Option<usize> {
        match self {
            Column::X => Some(0),
            Column::Y => Some(1),
            Column::Z => Some(2),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    decimals: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self { decimals: 6 }
    }
}

fn parse_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Values of the new atom as typed by the user.
pub struct Draft {
    pub symbol: String,
    pub xyz: [String; 3],
}

impl Default for Draft {
    fn default() -> Self {
        Self { symbol: String::new(), xyz: ["0.0".into(), "0.0".into(), "0.0".into()] }
    }
}

impl Draft {
    fn atom(&self) -> Option<(i32, [f64; 3])> {
        let number = elements::atomic_number(&self.symbol)?;
        Some((number, [parse_number(&self.xyz[0])?, parse_number(&self.xyz[1])?, parse_number(&self.xyz[2])?]))
    }

    pub fn symbol_valid(&self) -> bool {
        elements::atomic_number(&self.symbol).is_some()
    }

    pub fn number_valid(text: &str) -> bool {
        parse_number(text).is_some()
    }

    pub fn valid(&self) -> bool {
        self.atom().is_some()
    }
}

pub struct Editor {
    /// Atom index shown in each table row. A new tag swaps two atoms without moving the rows, so the
    /// rows are not always in index order.
    rows: Vec<usize>,
    pub decimals: usize,
    pub draft: Draft,
    /// The last user input error, shown under the table.
    pub error: String,
}

impl Editor {
    pub fn new(config: &Value, atoms: usize) -> Result<Self, String> {
        let config: Config = serde_json::from_value(config.clone()).map_err(|e| format!("Invalid configuration: {e}"))?;
        if !DECIMALS.contains(&config.decimals) {
            return Err(format!("Decimals must be between {} and {}", DECIMALS.start(), DECIMALS.end()));
        }
        Ok(Self { rows: (0..atoms).collect(), decimals: config.decimals, draft: Draft::default(), error: String::new() })
    }

    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// The atom shown in a row.
    #[cfg(test)]
    pub fn atom(&self, row: usize) -> usize {
        self.rows[row]
    }

    /// After a change made by another program: the row order is kept if the atoms are the same.
    pub fn sync(&mut self, atoms: usize) {
        if atoms != self.rows.len() {
            self.rows = (0..atoms).collect();
        }
    }

    pub fn text(&self, view: &View, row: usize, column: Column) -> String {
        let index = self.rows[row];
        let decimals = self.decimals;
        match column {
            Column::Tag => (index + 1).to_string(),
            Column::Symbol => elements::symbol(view.atomic_num[index]).unwrap_or("?").to_string(),
            Column::X => format!("{:.decimals$}", view.x[index]),
            Column::Y => format!("{:.decimals$}", view.y[index]),
            Column::Z => format!("{:.decimals$}", view.z[index]),
        }
    }

    /// Reports a user input error: nothing is changed, the table keeps showing the valid value.
    fn reject(&mut self, message: String) -> Result<(), String> {
        self.error = message;
        Ok(())
    }

    pub fn edit(&mut self, host: &mut impl Host, row: usize, column: Column, value: &str) -> Result<(), String> {
        let index = *self.rows.get(row).ok_or_else(|| format!("Row {row} does not exist"))?;
        let layout = Layout::new(self.rows.len());
        match column {
            Column::Tag => return self.change_tag(host, row, index, value),
            Column::Symbol => {
                let Some(number) = elements::atomic_number(value) else {
                    return self.reject(format!("Unknown element symbol: {}", value.trim()));
                };
                host.write(layout.atomic_num + 4 * index, &number.to_le_bytes())?;
                host.commit(json!({"action": "new_symbol", "index": index}))?;
            }
            _ => {
                let Some(number) = parse_number(value) else {
                    return self.reject(format!("Invalid coordinate: {}", value.trim()));
                };
                host.write(layout.coordinate(column.axis().unwrap(), index), &number.to_le_bytes())?;
                host.commit(json!({"action": "new_position", "index": index}))?;
            }
        }
        self.error.clear();
        Ok(())
    }

    /// A new tag swaps two atoms; both rows stay in place.
    fn change_tag(&mut self, host: &mut impl Host, row: usize, index: usize, value: &str) -> Result<(), String> {
        let count = self.rows.len();
        let Some(tag) = value.trim().parse::<usize>().ok().filter(|tag| (1..=count).contains(tag)) else {
            return self.reject(format!("Tag must be an integer from 1 to {count}"));
        };
        let other = tag - 1;
        if other == index {
            self.error.clear();
            return Ok(());
        }
        let layout = Layout::new(count);
        // the values of both atoms, swapped: four writes per atom, in place
        let (writes, details) = {
            let view = atomic_coordinates::view(host.data())?;
            let mut writes: Vec<(usize, Vec<u8>)> = Vec::new();
            for (a, b) in [(index, other), (other, index)] {
                writes.push((layout.atomic_num + 4 * a, view.atomic_num[b].to_le_bytes().to_vec()));
                for (axis, values) in [view.x, view.y, view.z].iter().enumerate() {
                    writes.push((layout.coordinate(axis, a), values[b].to_le_bytes().to_vec()));
                }
            }
            (writes, json!({"action": "swap_atoms_indices", "index_1": index, "index_2": other}))
        };
        for (offset, bytes) in writes {
            host.write(offset, &bytes)?;
        }
        host.commit(details)?;
        let other_row = self.rows.iter().position(|&i| i == other).ok_or("Corrupted row order")?;
        self.rows[row] = other;
        self.rows[other_row] = index;
        self.error.clear();
        Ok(())
    }

    pub fn remove(&mut self, host: &mut impl Host, rows: &[usize]) -> Result<(), String> {
        let mut rows: Vec<usize> = rows.iter().copied().filter(|&r| r < self.rows.len()).collect();
        rows.sort_unstable();
        rows.dedup();
        if rows.is_empty() {
            return Ok(());
        }
        let mut indices: Vec<usize> = rows.iter().map(|&row| self.rows[row]).collect();
        indices.sort_unstable();
        let bytes = {
            let view = atomic_coordinates::view(host.data())?;
            let keep = |i: &usize| indices.binary_search(i).is_err();
            let pick = |values: &[f64]| (0..view.len()).filter(keep).map(|i| values[i]).collect::<Vec<_>>();
            let numbers: Vec<i32> = (0..view.len()).filter(keep).map(|i| view.atomic_num[i]).collect();
            atomic_coordinates::encode(&numbers, &pick(view.x), &pick(view.y), &pick(view.z))?
        };
        host.replace(bytes, json!({"action": "remove_atoms", "indices": indices}))?;
        self.rows = (0..self.rows.len())
            .filter(|row| rows.binary_search(row).is_err())
            .map(|row| self.rows[row])
            .map(|index| index - indices.partition_point(|&removed| removed < index))
            .collect();
        self.error.clear();
        Ok(())
    }

    pub fn add(&mut self, host: &mut impl Host) -> Result<(), String> {
        let Some((number, [x, y, z])) = self.draft.atom() else {
            return self.reject("The new atom has invalid values".into());
        };
        let bytes = {
            let view = atomic_coordinates::view(host.data())?;
            let with = |values: &[f64], v: f64| values.iter().copied().chain([v]).collect::<Vec<_>>();
            let numbers: Vec<i32> = view.atomic_num.iter().copied().chain([number]).collect();
            atomic_coordinates::encode(&numbers, &with(view.x, x), &with(view.y, y), &with(view.z, z))?
        };
        host.replace(bytes, json!({"action": "add_atom"}))?;
        self.rows.push(self.rows.len());
        self.draft = Draft::default();
        self.error.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host: the node's data at an aligned address, as shared memory is.
    struct MockHost {
        words: Vec<u64>,
        len: usize,
        changes: Vec<Value>,
    }

    impl MockHost {
        fn new(bytes: &[u8]) -> Self {
            let mut host = MockHost { words: Vec::new(), len: 0, changes: Vec::new() };
            host.set(bytes);
            host
        }

        fn set(&mut self, bytes: &[u8]) {
            self.words = vec![0; bytes.len().div_ceil(8)];
            self.len = bytes.len();
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.words.as_mut_ptr() as *mut u8, bytes.len()) };
        }

        fn view(&self) -> View<'_> {
            atomic_coordinates::view(self.data()).unwrap()
        }
    }

    impl Host for MockHost {
        fn data(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.words.as_ptr() as *const u8, self.len) }
        }

        fn write(&mut self, offset: usize, bytes: &[u8]) -> Result<(), String> {
            assert!(offset + bytes.len() <= self.len);
            let data = unsafe { std::slice::from_raw_parts_mut(self.words.as_mut_ptr() as *mut u8, self.len) };
            data[offset..offset + bytes.len()].copy_from_slice(bytes);
            Ok(())
        }

        fn commit(&mut self, details: Value) -> Result<(), String> {
            self.changes.push(details);
            Ok(())
        }

        fn replace(&mut self, bytes: Vec<u8>, details: Value) -> Result<(), String> {
            self.set(&bytes);
            self.changes.push(details);
            Ok(())
        }
    }

    fn water() -> (Editor, MockHost) {
        let bytes = atomic_coordinates::encode(&[8, 1, 1], &[0.0, 0.76, -0.76], &[0.0, 0.59, 0.59], &[0.0; 3]).unwrap();
        (Editor::new(&json!({}), 3).unwrap(), MockHost::new(&bytes))
    }

    #[test]
    fn edits_in_place() {
        let (mut editor, mut host) = water();
        editor.edit(&mut host, 1, Column::X, "1.5").unwrap();
        editor.edit(&mut host, 2, Column::Symbol, "cl").unwrap();
        assert_eq!(host.view().x, &[0.0, 1.5, -0.76]);
        assert_eq!(host.view().atomic_num, &[8, 1, 17]);
        assert_eq!(host.changes, [json!({"action": "new_position", "index": 1}), json!({"action": "new_symbol", "index": 2})]);
        assert_eq!(editor.text(&host.view(), 1, Column::X), "1.500000");
    }

    #[test]
    fn rejects_invalid_input_without_changes() {
        let (mut editor, mut host) = water();
        editor.edit(&mut host, 0, Column::Y, "abc").unwrap();
        editor.edit(&mut host, 0, Column::Symbol, "Zz").unwrap();
        editor.edit(&mut host, 0, Column::Tag, "4").unwrap();
        assert!(host.changes.is_empty());
        assert!(!editor.error.is_empty());
    }

    #[test]
    fn swaps_by_tag_and_keeps_rows() {
        let (mut editor, mut host) = water();
        editor.edit(&mut host, 0, Column::Tag, "3").unwrap();
        assert_eq!(host.view().atomic_num, &[1, 1, 8]);
        assert_eq!(host.view().x, &[-0.76, 0.76, 0.0]);
        // row 0 still shows the oxygen, now atom 3
        assert_eq!((editor.atom(0), editor.text(&host.view(), 0, Column::Symbol)), (2, "O".to_string()));
        assert_eq!(host.changes[0], json!({"action": "swap_atoms_indices", "index_1": 0, "index_2": 2}));
    }

    #[test]
    fn removes_and_adds_atoms() {
        let (mut editor, mut host) = water();
        editor.remove(&mut host, &[0, 2]).unwrap();
        assert_eq!((host.view().atomic_num, host.view().x), (&[1][..], &[0.76][..]));
        assert_eq!(host.changes[0], json!({"action": "remove_atoms", "indices": [0, 2]}));
        editor.draft.symbol = "N".into();
        editor.draft.xyz[2] = "2,5".into();
        editor.add(&mut host).unwrap();
        assert_eq!((host.view().atomic_num, host.view().z), (&[1, 7][..], &[0.0, 2.5][..]));
        assert_eq!(editor.rows(), 2);
    }
}

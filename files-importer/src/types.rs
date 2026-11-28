// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! What the parsers produce: a tree of nodes whose data is already in the binary layouts of
//! mircmd-chemistry-data. lib.rs hands the nodes to the host.

use mircmd_chemistry_data::{atomic_coordinates, molecule, volume_cube};

pub type NodeId = u32;

pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub type_id: String,
    pub data: Vec<u8>,
    pub children: Vec<NodeId>,
}

pub struct Tree {
    pub root: NodeId,
    pub nodes: Vec<Node>,
}

pub struct AtomicCoordinates {
    pub atomic_num: Vec<i32>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

pub struct Molecule {
    #[allow(dead_code)] // the layout stores atomic_num.len()
    pub n_atoms: i32,
    pub atomic_num: Vec<i32>,
    pub charge: i32,
    pub name: String,
}

pub struct VolumeCube {
    pub comment1: String,
    pub comment2: String,
    pub box_origin: Vec<f64>,
    pub steps_number: (usize, usize, usize),
    pub steps_size: Vec<Vec<f64>>,
    /// [n1][n2][n3], the last index changing fastest
    pub cube_data: Vec<f64>,
}

pub trait Encode {
    fn encode(&self) -> Result<Vec<u8>, String>;
}

/// The node data of a parsed object, in its binary layout.
pub fn encode<T: Encode>(value: &T) -> Result<Vec<u8>, String> {
    value.encode()
}

impl Encode for AtomicCoordinates {
    fn encode(&self) -> Result<Vec<u8>, String> {
        atomic_coordinates::encode(&self.atomic_num, &self.x, &self.y, &self.z)
    }
}

impl Encode for Molecule {
    fn encode(&self) -> Result<Vec<u8>, String> {
        Ok(molecule::encode(&self.atomic_num, self.charge, &self.name))
    }
}

impl Encode for VolumeCube {
    fn encode(&self) -> Result<Vec<u8>, String> {
        let vec3 = |v: &[f64]| -> Result<[f64; 3], String> {
            v.try_into().map_err(|_| "a vector must have 3 components".to_string())
        };
        let steps = match self.steps_size.as_slice() {
            [a, b, c] => [vec3(a)?, vec3(b)?, vec3(c)?],
            _ => return Err("there must be 3 step vectors".into()),
        };
        let (n1, n2, n3) = self.steps_number;
        volume_cube::encode(&self.comment1, &self.comment2, vec3(&self.box_origin)?, steps, [n1, n2, n3], &self.cube_data)
    }
}

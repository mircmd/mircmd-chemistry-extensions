// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The visualizer's input, built from the node's bytes in the layouts of mircmd-chemistry-data.
//! The bytes are a copy the host gave (`node.read`): the visualizer turns them into GPU buffers anyway.

use mircmd_chemistry_data::{atomic_coordinates, volume_cube};

pub struct AtomicCoordinates {
    pub atomic_num: Vec<i32>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

impl AtomicCoordinates {
    pub fn from_layout(data: &[u8]) -> Result<Self, String> {
        let words = aligned(data);
        let view = atomic_coordinates::view(as_bytes(&words, data.len()))?;
        Ok(Self {
            atomic_num: view.atomic_num.to_vec(),
            x: view.x.to_vec(),
            y: view.y.to_vec(),
            z: view.z.to_vec(),
        })
    }
}

pub struct VolumeCube {
    pub comment1: String,
    pub comment2: String,
    pub box_origin: Vec<f64>,
    pub steps_number: (usize, usize, usize),
    pub steps_size: Vec<Vec<f64>>,
    /// [x][y][z]
    pub cube_data: Vec<Vec<Vec<f64>>>,
}

impl VolumeCube {
    pub fn from_layout(data: &[u8]) -> Result<Self, String> {
        let words = aligned(data);
        let view = volume_cube::view(as_bytes(&words, data.len()))?;
        let [nx, ny, nz] = view.dims;
        let cube_data = (0..nx)
            .map(|x| {
                (0..ny)
                    .map(|y| view.values[(x * ny + y) * nz..(x * ny + y + 1) * nz].to_vec())
                    .collect()
            })
            .collect();
        Ok(Self {
            comment1: view.comment1.into(),
            comment2: view.comment2.into(),
            box_origin: view.origin.to_vec(),
            steps_number: (nx, ny, nz),
            steps_size: view.steps.iter().map(|s| s.to_vec()).collect(),
            cube_data,
        })
    }
}

/// The layouts are read in place where they are aligned; a copied Vec<u8> may not be.
fn aligned(bytes: &[u8]) -> Vec<u64> {
    let mut words = vec![0u64; bytes.len().div_ceil(8)];
    // SAFETY: the words cover at least bytes.len() bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr() as *mut u8, bytes.len()) };
    words
}

fn as_bytes(words: &[u64], len: usize) -> &[u8] {
    // SAFETY: a u64 slice is readable as bytes; len never exceeds its size.
    unsafe { std::slice::from_raw_parts(words.as_ptr() as *const u8, len) }
}

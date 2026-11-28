// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The visualizer's input, built from the node's bytes in the layouts of mircmd-chemistry-data. The
//! bytes are read in place from the host's shared memory; the visualizer keeps its own copy, since it
//! turns the atoms into GPU buffers and the cube into meshes anyway.

use mircmd_chemistry_data::{atomic_coordinates, volume_cube};

#[derive(Default)]
pub struct AtomicCoordinates {
    pub atomic_num: Vec<i32>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

impl AtomicCoordinates {
    pub fn from_layout(data: &[u8]) -> Result<Self, String> {
        let view = atomic_coordinates::view(data)?;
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
        let view = volume_cube::view(data)?;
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

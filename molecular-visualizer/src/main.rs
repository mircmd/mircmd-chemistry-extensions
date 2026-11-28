// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Molecular Visualizer: a Mir Commander program (process protocol v1) for molecules, coordinate
//! sets and volume cubes.
//!
//! The renderer is the wgpu visualizer from the experiments; it draws offscreen on the GPU, and the
//! frames are read back into the window's frame in the host's shared memory.

// The renderer keeps some code of the experiments that this program does not use, and fields of the
// data it does not show.
#![allow(dead_code)]

mod atom;
mod bond;
mod bonds;
mod calculations;
mod config;
mod coordinate_axes;
mod core;
mod image_export;
mod isosurface;
mod molecule;
mod program;
mod renderer;
mod scene;
mod shared_lib;
mod smaa;
mod types;
mod utils;
mod vertex_buffer;
mod volume_cube;

fn main() {
    program::run();
}

// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Molecular Visualizer (GPU): a Mir Commander program (WASM protocol v1, surface "gpu") for
//! `mircmd:chemistry:atomic_coordinates` and `mircmd:chemistry:volume_cube`.
//!
//! A WebAssembly component that draws through `wasi:webgpu`: the host runs its GPU calls on Metal /
//! Vulkan / DX12 and shows the frames in the window's native view. The renderer is the wgpu
//! visualizer from the experiments; `wgpu` here is a module with wgpu's API over wasi:webgpu.

// The renderer keeps some code of the experiments that this program does not use, and fields of the
// data it does not show.
#![allow(dead_code)]

wit_bindgen::generate!({
    path: "wit",
    world: "program",
    generate_all,
});

mod atom;
mod bond;
mod bonds;
mod calculations;
mod config;
mod coordinate_axes;
pub mod core;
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
mod wgpu;

struct Component;

impl Guest for Component {
    async fn init() -> Result<(), String> {
        program::init().await
    }

    fn frame() -> u32 {
        program::frame()
    }

    fn resize(width: u32, height: u32) {
        program::resize(width, height);
    }

    async fn mouse(kind: u32, x: i32, y: i32, buttons: u32) {
        program::mouse(kind, x, y, buttons).await;
    }

    fn wheel(x: i32, y: i32, delta: i32) {
        program::wheel(x, y, delta);
    }

    fn panel_blocks() -> Option<String> {
        program::panel_blocks()
    }

    async fn panel_action(action: String, payload: String) {
        program::panel_action(&action, &payload).await;
    }

    fn key(kind: u32, key: u32, modifiers: u32) {
        program::key(kind, key, modifiers);
    }

    fn context_menu() -> Option<String> {
        program::context_menu()
    }
}

export!(Component);

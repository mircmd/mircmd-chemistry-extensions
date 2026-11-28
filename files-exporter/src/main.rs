// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry files exporter (Mir Commander extension, process protocol v1).
//!
//! The formats are declared in manifest.yaml; the host checks the settings against the format's
//! schema (schemas/) and asks to export a node into a temporary file. The node's data is read in
//! place from the host's shared memory.

mod xyz;

use mircmd_extension_sdk::Node;
use mircmd_extension_sdk::exporter::{self, Context};
use serde_json::Value;
use std::path::Path;

fn export(ctx: &Context, format_id: &str, settings: &Value, node: &Node, output: &Path) -> Result<(), String> {
    let content = match format_id {
        "xyz" => xyz::render(&ctx.node_data(node.id)?, settings)?,
        _ => return Err(format!("Unsupported export format: {format_id}")),
    };
    std::fs::write(output, content).map_err(|error| format!("Cannot write {}: {error}", output.display()))
}

fn main() {
    exporter::run(export);
}

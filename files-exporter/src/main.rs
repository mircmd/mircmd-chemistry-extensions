// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry files exporter (Mir Commander extension, process protocol v1).
//!
//! The formats are declared in manifest.yaml; the host checks the settings against the format's
//! schema (schemas/) and asks to export a node into a temporary file. The node's data is read in
//! place from the host's shared memory.

mod xyz;

use mircmd_extension_sdk::ExportRequest;
use mircmd_extension_sdk::exporter::{self, Context};

fn export(ctx: &Context, request: &ExportRequest) -> Result<(), String> {
    let content = match request.format.as_str() {
        "xyz" => xyz::render(&ctx.node_data(request.tree.id)?, &request.settings)?,
        format => return Err(format!("Unsupported export format: {format}")),
    };
    let output = &request.output;
    std::fs::write(output, content).map_err(|error| format!("Cannot write {}: {error}", output.display()))
}

fn main() {
    exporter::run(export);
}

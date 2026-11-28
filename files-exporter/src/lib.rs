// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry files exporter (Mir Commander WASM extension, protocol v1): the node's data is mapped
//! read-only into this module, the output goes to the host, which writes the file.

mod xyz;

use mircmd_extension_sdk::exporter::{Format, write};

fn formats() -> Vec<Format> {
    vec![Format {
        id: "xyz".into(),
        name: "XYZ".into(),
        extensions: vec!["xyz".into()],
        supported_node_types: vec![mircmd_chemistry_data::ATOMIC_COORDINATES.into()],
        settings_schema: Some(include_str!("xyz.schema.json").into()),
    }]
}

fn export(format_id: &str, settings: &str, data: &[u8]) -> Result<(), String> {
    let content = match format_id {
        "xyz" => xyz::render(data, settings)?,
        _ => return Err(format!("Unsupported export format: {format_id}")),
    };
    write(content.as_bytes())
}

mircmd_extension_sdk::export_exporter!(formats, export);

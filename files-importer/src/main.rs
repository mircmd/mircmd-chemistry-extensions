// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry files importer (Mir Commander extension, process protocol v1).
//!
//! The host asks to import a file by path; the importer reads it, the parsers recognise the format
//! by the content and build the nodes, which are handed to the host (the SDK packs their data into
//! staging buffers that become the host's shared memory).

mod parsers;
mod periodic_table;
mod types;

use mircmd_extension_sdk::Level;
use mircmd_extension_sdk::importer::{self, Context, Import, NodeId};
use std::borrow::Cow;
use std::path::Path;
use types::Tree;

type ParserTestFn = fn(&str) -> Result<bool, String>;
type ParserParseFn = fn(&str, &str) -> Result<Tree, String>;

const PARSERS: &[(&str, ParserTestFn, ParserParseFn)] = &[
    ("XYZ", parsers::xyz::test, parsers::xyz::parse),
    ("Gaussian Cube", parsers::cube::test, parsers::cube::parse),
    ("UNEX", parsers::unex::test, parsers::unex::parse),
    ("Cfour", parsers::cfour::test, parsers::cfour::parse),
    ("MDL Mol V2000", parsers::mdlmol2000::test, parsers::mdlmol2000::parse),
    ("Gaussian", parsers::gaussian::test, parsers::gaussian::parse),
    ("ORCA", parsers::orca::test, parsers::orca::parse),
    ("Psi4", parsers::psi4::test, parsers::psi4::parse),
    ("Q-Chem", parsers::qchem::test, parsers::qchem::parse),
    ("NWChem", parsers::nwchem::test, parsers::nwchem::parse),
    ("xTB", parsers::xtb::test, parsers::xtb::parse),
    ("GAMESS-UK", parsers::gamess_uk::test, parsers::gamess_uk::parse),
    ("GAMESS", parsers::gamess::test, parsers::gamess::parse),
    ("GAMESS DAT", parsers::gamess_dat::test, parsers::gamess_dat::parse),
    ("Turbomole", parsers::turbomole::test, parsers::turbomole::parse),
    ("Molpro", parsers::molpro::test, parsers::molpro::parse),
    ("Molcas", parsers::molcas::test, parsers::molcas::parse),
    ("ADF", parsers::adf::test, parsers::adf::parse),
    ("DALTON", parsers::dalton::test, parsers::dalton::parse),
    ("Jaguar", parsers::jaguar::test, parsers::jaguar::parse),
    ("MOPAC", parsers::mopac::test, parsers::mopac::parse),
    ("Gaussian FChk", parsers::fchk::test, parsers::fchk::parse),
    ("CJSON", parsers::cjson::test, parsers::cjson::parse),
];

fn parse(content: &str, file_name: &str) -> Result<Option<Tree>, String> {
    let mut errors: Vec<String> = Vec::new();
    for (name, test_fn, parse_fn) in PARSERS {
        match test_fn(content) {
            Ok(true) => match parse_fn(content, file_name) {
                Ok(tree) => return Ok(Some(tree)),
                Err(e) => errors.push(format!("{}: {}", name, e)),
            },
            Ok(false) => continue,
            Err(e) => errors.push(format!("{}: {}", name, e)),
        }
    }
    if errors.is_empty() {
        Ok(None)
    } else {
        Err(format!("No suitable parser found for file. {}", errors.join("; ")))
    }
}

/// Hands the nodes to the host, parents first.
fn add_tree(ctx: &mut Context, tree: Tree) -> Result<(), String> {
    let mut nodes: Vec<Option<types::Node>> = tree.nodes.into_iter().map(Some).collect();
    let index = |nodes: &[Option<types::Node>], id| nodes.iter().position(|n| n.as_ref().is_some_and(|n| n.id == id));
    let mut stack: Vec<(types::NodeId, Option<NodeId>)> = vec![(tree.root, None)];
    while let Some((id, parent)) = stack.pop() {
        let at = index(&nodes, id).ok_or_else(|| format!("Missing or repeated node {id}"))?;
        let node = nodes[at].take().unwrap();
        let host_id = ctx.add_node(parent, &node.name, &node.type_id, &node.data)?;
        stack.extend(node.children.iter().rev().map(|&child| (child, Some(host_id))));
    }
    Ok(())
}

fn import(ctx: &mut Context, path: &Path) -> Result<Import, String> {
    let data = std::fs::read(path).map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    // the root node is named after the file
    let file_name = path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default();
    // only a file with invalid UTF-8 is copied (with replacement characters)
    let content = String::from_utf8_lossy(&data);
    if let Cow::Owned(_) = content {
        ctx.log(Level::Debug, "the file is not valid UTF-8");
    }
    match parse(&content, &file_name)? {
        Some(tree) => {
            add_tree(ctx, tree)?;
            Ok(Import::Done)
        }
        None => Ok(Import::NotMine),
    }
}

fn main() {
    importer::run(|ctx, path| import(ctx, path).into());
}

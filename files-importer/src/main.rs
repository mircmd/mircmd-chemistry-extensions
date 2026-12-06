// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Chemistry files importer (Mir Commander extension, process protocol v1).
//!
//! The host asks to import a file by path; the importer reads it, the parsers recognise the format
//! by the content and build the nodes, which are handed to the host (the SDK packs their data into
//! staging buffers that become the host's shared memory).

mod parsers;
mod types;

use mircmd_extension_sdk::Level;
use mircmd_extension_sdk::importer::{self, Context, Import, NodeId};
use std::borrow::Cow;
use std::collections::HashMap;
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
    let mut host_ids: Vec<NodeId> = Vec::new();
    for (node, parent) in parents_first(tree)? {
        let parent = parent.map(|at| host_ids[at]);
        host_ids.push(ctx.add_node(parent, &node.name, &node.type_id, &node.data)?);
    }
    Ok(())
}

/// The nodes of the tree in the order the host takes them: a parent before its children, the
/// children in order; with each the place of its parent in this order. Linear in the number of nodes.
fn parents_first(tree: Tree) -> Result<Vec<(types::Node, Option<usize>)>, String> {
    let mut nodes: HashMap<types::NodeId, types::Node> = HashMap::with_capacity(tree.nodes.len());
    for node in tree.nodes {
        if let Some(repeated) = nodes.insert(node.id, node) {
            return Err(format!("Repeated node {}", repeated.id));
        }
    }
    let mut ordered = Vec::with_capacity(nodes.len());
    let mut stack: Vec<(types::NodeId, Option<usize>)> = vec![(tree.root, None)];
    while let Some((id, parent)) = stack.pop() {
        // a node met twice is gone the second time
        let node = nodes.remove(&id).ok_or_else(|| format!("Missing or repeated node {id}"))?;
        let at = ordered.len();
        stack.extend(node.children.iter().rev().map(|&child| (child, Some(at))));
        ordered.push((node, parent));
    }
    Ok(ordered)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: types::NodeId, children: &[types::NodeId]) -> types::Node {
        types::Node { id, name: id.to_string(), type_id: "t".into(), data: Vec::new(), children: children.to_vec() }
    }

    fn order(tree: Tree) -> Result<Vec<(types::NodeId, Option<usize>)>, String> {
        Ok(parents_first(tree)?.into_iter().map(|(node, parent)| (node.id, parent)).collect())
    }

    #[test]
    fn parents_come_before_their_children_in_order() {
        let tree = Tree { root: 1, nodes: vec![node(3, &[]), node(1, &[2, 4]), node(2, &[3]), node(4, &[])] };
        assert_eq!(order(tree), Ok(vec![(1, None), (2, Some(0)), (3, Some(1)), (4, Some(0))]));
    }

    #[test]
    fn a_missing_or_repeated_node_is_an_error() {
        let missing = Tree { root: 1, nodes: vec![node(1, &[2])] };
        assert!(order(missing).is_err());
        let twice = Tree { root: 1, nodes: vec![node(1, &[2, 2]), node(2, &[])] };
        assert!(order(twice).is_err());
        let repeated = Tree { root: 1, nodes: vec![node(1, &[]), node(1, &[])] };
        assert!(order(repeated).is_err());
    }

    #[test]
    fn a_trajectory_of_many_nodes_is_ordered_quickly() {
        let n = 200_000;
        let mut nodes: Vec<types::Node> = (1..=n).map(|id| node(id, &[])).collect();
        nodes.push(node(0, &(1..=n).collect::<Vec<_>>()));
        let ordered = order(Tree { root: 0, nodes }).unwrap();
        assert_eq!((ordered.len(), ordered[n as usize]), (n as usize + 1, (n, Some(0))));
    }
}

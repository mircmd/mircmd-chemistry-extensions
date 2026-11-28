// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! Which coordinate set of its subtree a window shows, as the Python visualizer of Mir Commander
//! 0.2.0 chose it (`_atomic_coordinates_node`):
//!
//! - a root that is an `atomic_coordinates` leaf is the only set;
//! - otherwise the sets are the `atomic_coordinates` children of the root, in order; with the
//!   window argument `all` also those of the descendants, depth first;
//! - a volume cube without such children shows the sets of its molecule child, if it has one.
//!
//! "Coordinates set → Next / Previous" of the menu moves along the sets and stops at their ends.

use mircmd_chemistry_data::{ATOMIC_COORDINATES, MOLECULE, VOLUME_CUBE};
use mircmd_extension_sdk::{Node, NodeId};

pub(super) struct Navigation {
    all: bool,
    sets: Vec<NodeId>,
    index: usize,
}

impl Navigation {
    pub fn new(root: &Node, all: bool) -> Self {
        Navigation {
            all,
            sets: coordinate_sets(root, all),
            index: 0,
        }
    }

    /// The shown coordinate set, if the subtree has any.
    pub fn shown(&self) -> Option<NodeId> {
        self.sets.get(self.index).copied()
    }

    /// Shows the next set; false at the last one.
    pub fn next(&mut self) -> bool {
        let next = self.index + 1 < self.sets.len();
        self.index += next as usize;
        next
    }

    /// Shows the previous set; false at the first one.
    pub fn previous(&mut self) -> bool {
        let previous = self.index > 0;
        self.index -= previous as usize;
        previous
    }

    /// Finds the sets again after the subtree has changed: the shown one stays if it is still
    /// there. Returns whether the shown set has changed.
    pub fn update(&mut self, root: &Node) -> bool {
        let shown = self.shown();
        self.sets = coordinate_sets(root, self.all);
        self.index = match shown.and_then(|id| self.sets.iter().position(|&set| set == id)) {
            Some(index) => index,
            None => self.index.min(self.sets.len().saturating_sub(1)),
        };
        self.shown() != shown
    }
}

fn coordinate_sets(root: &Node, all: bool) -> Vec<NodeId> {
    if root.node_type == ATOMIC_COORDINATES && root.children.is_empty() {
        return vec![root.id];
    }
    let mut sets = Vec::new();
    collect(root, all, &mut sets);
    if sets.is_empty()
        && root.node_type == VOLUME_CUBE
        && let Some(molecule) = root.children.iter().find(|child| child.node_type == MOLECULE)
    {
        collect(molecule, all, &mut sets);
    }
    sets
}

fn collect(parent: &Node, all: bool, sets: &mut Vec<NodeId>) {
    for child in &parent.children {
        if child.node_type == ATOMIC_COORDINATES {
            sets.push(child.id);
        } else if all && !child.children.is_empty() {
            collect(child, all, sets);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: NodeId, node_type: &str, children: Vec<Node>) -> Node {
        Node {
            id,
            name: format!("n{id}"),
            node_type: node_type.into(),
            size: 0,
            version: 0,
            children,
        }
    }

    fn coordinates(id: NodeId) -> Node {
        node(id, ATOMIC_COORDINATES, vec![])
    }

    /// A molecule with a set and an optimization group of two steps.
    fn molecule() -> Node {
        let group = node(
            3,
            "mircmd:chemistry:atomic_coordinates_group",
            vec![coordinates(4), coordinates(5)],
        );
        node(1, MOLECULE, vec![coordinates(2), group, coordinates(6)])
    }

    #[test]
    fn sets_of_the_children_or_of_all_descendants() {
        assert_eq!(coordinate_sets(&molecule(), false), [2, 6]);
        assert_eq!(coordinate_sets(&molecule(), true), [2, 4, 5, 6]);
        assert_eq!(coordinate_sets(&coordinates(7), false), [7]);
        let cube = node(8, VOLUME_CUBE, vec![coordinates(9)]);
        assert_eq!(coordinate_sets(&cube, false), [9]);
        let cube = node(8, VOLUME_CUBE, vec![molecule()]);
        assert_eq!(coordinate_sets(&cube, false), [2, 6]);
    }

    #[test]
    fn moves_and_stops_at_the_ends() {
        let mut navigation = Navigation::new(&molecule(), true);
        assert_eq!(navigation.shown(), Some(2));
        assert!(!navigation.previous());
        assert!(navigation.next() && navigation.next() && navigation.next());
        assert_eq!(navigation.shown(), Some(6));
        assert!(!navigation.next());
        assert!(navigation.previous());
        assert_eq!(navigation.shown(), Some(5));
    }

    #[test]
    fn keeps_the_shown_set_when_the_tree_changes() {
        let mut navigation = Navigation::new(&molecule(), false);
        navigation.next();
        let mut root = molecule();
        root.children.insert(0, coordinates(10));
        assert!(!navigation.update(&root));
        assert_eq!(navigation.shown(), Some(6));
        let empty = node(1, MOLECULE, vec![]);
        assert!(navigation.update(&empty));
        assert_eq!(navigation.shown(), None);
    }
}

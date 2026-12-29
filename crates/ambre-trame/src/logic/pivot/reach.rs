//! Which pivot tables read which, and the order to work them out.
//!
//! The place of a table is known only once it is worked out. For the order,
//! a table can stand on any cell right of its corner and below it. So the
//! order depends on the document alone, never on the last figures.

use ambre_bus::{CellPos, CellRect};
use ambre_core::index::{IdxVec, Pos};
use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

use super::settle::{Indices, Tabled, Worked};
use crate::logic::formula::engine::FormulaEngine;

/// Tables to work out together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Group {
    /// A table no figure of its own can reach.
    Alone(Pos<Tabled>),
    /// Tables whose figures can reach each other, the smaller id first.
    Looped(Vec<Pos<Tabled>>),
}

/// The tables in the order to work them out. Each one goes after those it
/// reads, and after those that keep a cell the two would share.
pub(super) fn order(
    tables: &IdxVec<Tabled, Worked>,
    engine: &FormulaEngine,
    indices: &Indices,
) -> Vec<Group> {
    let all: Vec<Pos<Tabled>> = tables.positions().into_iter().collect();
    let mut graph = reads(tables, &all, engine, indices, Worked::could_cover);
    // Of two tables that meet, the smaller id stays (`PIVOT-013`).
    for (at, table) in tables.iter_enumerated() {
        for (other, after) in tables.iter_enumerated() {
            if at < other && table.asked().sheet == after.asked().sheet {
                graph.add_edge(node(at), node(other), ());
            }
        }
    }
    // The search answers the last group first.
    let mut groups = groups(&graph);
    groups.reverse();
    groups
}

/// The tables of `among` that truly read themselves, by the cells they cover
/// now.
pub(super) fn looped(
    tables: &IdxVec<Tabled, Worked>,
    among: &[Pos<Tabled>],
    engine: &FormulaEngine,
    indices: &Indices,
) -> Vec<Pos<Tabled>> {
    let graph = reads(tables, among, engine, indices, Worked::covers);
    groups(&graph)
        .into_iter()
        .flat_map(|group| match group {
            Group::Alone(_) => Vec::new(),
            Group::Looped(members) => members,
        })
        .collect()
}

/// An edge from each table of `among` to each one that reads a cell of it.
fn reads(
    tables: &IdxVec<Tabled, Worked>,
    among: &[Pos<Tabled>],
    engine: &FormulaEngine,
    indices: &Indices,
    covers: impl Fn(&Worked) -> Option<CellRect>,
) -> DiGraph<Pos<Tabled>, ()> {
    let mut graph = DiGraph::new();
    for at in tables.positions() {
        graph.add_node(at);
    }
    for &from in among {
        let Some(table) = tables.get(from) else {
            continue;
        };
        let sheet = table.asked().sheet;
        let Some(rect) = covers(table) else {
            continue;
        };
        let readers = engine.readers_of(sheet, rect, indices);
        for &to in among {
            let Some(other) = tables.get(to) else {
                continue;
            };
            let direct = other.reads_in(sheet, rect);
            let through = || {
                readers.iter().any(|cell| {
                    indices.get(&cell.sheet).is_some_and(|index| {
                        match (cell.row.pos(index), cell.col.pos(index)) {
                            (Some(row), Some(col)) => {
                                let at = CellPos::new(row, col);
                                other.reads_in(cell.sheet, CellRect::cell(at))
                            }
                            _ => false,
                        }
                    })
                })
            };
            if direct || through() {
                graph.add_edge(node(from), node(to), ());
            }
        }
    }
    graph
}

fn node(at: Pos<Tabled>) -> NodeIndex {
    NodeIndex::new(at.to_usize())
}

/// The components of `graph`, the last first.
fn groups(graph: &DiGraph<Pos<Tabled>, ()>) -> Vec<Group> {
    tarjan_scc(graph)
        .into_iter()
        .map(|nodes| {
            let looped =
                nodes.len() > 1 || nodes.iter().any(|node| graph.contains_edge(*node, *node));
            let mut members: Vec<Pos<Tabled>> = nodes
                .into_iter()
                .filter_map(|node| graph.node_weight(node).copied())
                .collect();
            members.sort_unstable();
            match members.as_slice() {
                [one] if !looped => Group::Alone(*one),
                _ => Group::Looped(members),
            }
        })
        .collect()
}

//! Pattern: Pipeline step "order" - dependencies first. The sort is `petgraph` (Tarjan): it emits a node only after everything it needs, and otherwise
//! keeps the given order (allow list, tags oldest first). Nodes are indices; `needs[i]` names what node `i` needs.

use anyhow::{ensure, Result};
use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

/// The indices of `needs` so that every node comes after the nodes it needs.
///
/// # Errors
/// The needs form a cycle: nothing of it could be entered first.
pub(super) fn dependencies_first(names: &[String], needs: &[Vec<usize>]) -> Result<Vec<usize>> {
    let mut graph = DiGraph::<(), ()>::new();
    for _ in needs {
        graph.add_node(());
    }
    for (from, to) in needs.iter().enumerate() {
        for &t in to {
            graph.add_edge(NodeIndex::new(from), NodeIndex::new(t), ());
        }
    }
    let mut order = Vec::with_capacity(needs.len());
    for group in tarjan_scc(&graph) {
        ensure!(
            group.len() == 1,
            "dependency cycle, nothing of it can be entered first: {}",
            group
                .iter()
                .map(|n| names[n.index()].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        order.push(group[0].index());
    }
    Ok(order)
}

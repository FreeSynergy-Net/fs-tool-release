//! Pattern: Pipeline step "order" - dependencies first. The sort is `petgraph` (Tarjan): it emits a node only after everything it needs, and otherwise
//! keeps the given order (allow list, tags oldest first). Nodes are indices; `needs[i]` names what node `i` needs, each with the reason (so a cycle can print its edges).

use anyhow::{ensure, Result};
use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

/// One edge of the graph: the node needed and why (printed when the edge is part of a cycle).
#[derive(Debug, Clone)]
pub(super) struct Need {
    pub on: usize,
    pub why: String,
}

/// The edges of a cycle, one per line: `<from> needs <to> because <why>`.
fn cycle_edges(names: &[String], needs: &[Vec<Need>], group: &[NodeIndex]) -> String {
    let inside = |i: usize| group.iter().any(|n| n.index() == i);
    let mut lines = Vec::new();
    for n in group {
        for e in needs[n.index()].iter().filter(|e| inside(e.on)) {
            lines.push(format!(
                "  {} needs {} because {}",
                names[n.index()],
                names[e.on],
                e.why
            ));
        }
    }
    lines.sort();
    lines.join("\n")
}

/// The indices of `needs` so that every node comes after the nodes it needs.
///
/// # Errors
/// The needs form a cycle: nothing of it could be entered first.
pub(super) fn dependencies_first(names: &[String], needs: &[Vec<Need>]) -> Result<Vec<usize>> {
    let mut graph = DiGraph::<(), ()>::new();
    for _ in needs {
        graph.add_node(());
    }
    for (from, to) in needs.iter().enumerate() {
        for t in to {
            graph.add_edge(NodeIndex::new(from), NodeIndex::new(t.on), ());
        }
    }
    let mut order = Vec::with_capacity(needs.len());
    for group in tarjan_scc(&graph) {
        ensure!(
            group.len() == 1,
            "dependency cycle, nothing of it can be entered first: {}\nthe edges that close it:\n{}",
            group
                .iter()
                .map(|n| names[n.index()].as_str())
                .collect::<Vec<_>>()
                .join(", "),
            cycle_edges(names, needs, &group)
        );
        order.push(group[0].index());
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::{dependencies_first, Need};

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_cycle_prints_every_edge_that_closes_it() {
        let n = names(&["r v0.6.13", "r v0.6.2", "r v0.6.3"]);
        let need = |on, why: &str| Need {
            on,
            why: why.into(),
        };
        let needs = vec![
            vec![need(1, "P requires Q ^0.6 which v0.6.2 brings")],
            vec![need(0, "oldest first")],
            vec![],
        ];
        let e = dependencies_first(&n, &needs).unwrap_err().to_string();
        assert!(
            e.contains("r v0.6.13 needs r v0.6.2 because P requires Q ^0.6 which v0.6.2 brings"),
            "{e}"
        );
        assert!(
            e.contains("r v0.6.2 needs r v0.6.13 because oldest first"),
            "{e}"
        );
        assert!(
            !e.contains("v0.6.3 needs"),
            "an edge outside the cycle is not printed: {e}"
        );
    }

    #[test]
    fn without_a_cycle_the_needed_comes_first() {
        let n = names(&["a", "b"]);
        let needs = vec![
            vec![Need {
                on: 1,
                why: "x".into(),
            }],
            vec![],
        ];
        assert_eq!(dependencies_first(&n, &needs).unwrap(), [1, 0]);
    }
}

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

/// The result of an ordering that does not stop at a cycle: what can be entered (dependencies first) and what cannot, with the reason.
#[derive(Debug, Default)]
pub(super) struct Partial {
    pub order: Vec<usize>,
    /// Every node that is in a cycle or needs one that is held back, with the line that says why.
    pub held: Vec<(usize, String)>,
}

/// Like [`dependencies_first`], but a really bad group (a cycle) is quarantined, not fatal: its nodes and everything that needs them are
/// held back with a reason, and every other node is ordered as usual, so one bad group never blocks an unrelated repo.
pub(super) fn dependencies_first_partial(names: &[String], needs: &[Vec<Need>]) -> Partial {
    let mut graph = DiGraph::<(), ()>::new();
    for _ in needs {
        graph.add_node(());
    }
    for (from, to) in needs.iter().enumerate() {
        for t in to {
            graph.add_edge(NodeIndex::new(from), NodeIndex::new(t.on), ());
        }
    }
    let mut out = Partial::default();
    let mut why: Vec<Option<String>> = vec![None; needs.len()];
    // `tarjan_scc` emits a group only after every group it needs, so one pass in its order is enough
    for group in tarjan_scc(&graph) {
        let looped = group.len() > 1
            || needs[group[0].index()]
                .iter()
                .any(|e| e.on == group[0].index());
        if looped {
            let text = format!(
                "dependency cycle, nothing of it can be entered first: {}\nthe edges that close it:\n{}",
                group.iter().map(|n| names[n.index()].as_str()).collect::<Vec<_>>().join(", "),
                cycle_edges(names, needs, &group)
            );
            for n in &group {
                why[n.index()] = Some(text.clone());
            }
            continue;
        }
        let i = group[0].index();
        if let Some(blocker) = needs[i].iter().find(|e| why[e.on].is_some()) {
            why[i] = Some(format!("needs {}, which is held back", names[blocker.on]));
        } else {
            out.order.push(i);
        }
    }
    out.held = why
        .into_iter()
        .enumerate()
        .filter_map(|(i, w)| Some((i, w?)))
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::{dependencies_first, dependencies_first_partial, Need};

    #[test]
    fn a_cycle_is_quarantined_and_the_unrelated_node_is_still_ordered() {
        let n = names(&["a", "b", "c", "d"]);
        let need = |on| Need {
            on,
            why: "x".into(),
        };
        // a <-> b is a cycle, c needs a, d is unrelated
        let needs = vec![vec![need(1)], vec![need(0)], vec![need(0)], vec![]];
        let p = dependencies_first_partial(&n, &needs);
        assert_eq!(p.order, [3]);
        let held: Vec<usize> = p.held.iter().map(|h| h.0).collect();
        assert_eq!(
            held,
            [0, 1, 2]
                .iter()
                .copied()
                .filter(|i| held.contains(i))
                .collect::<Vec<_>>()
        );
        assert_eq!(held.len(), 3);
        assert!(p
            .held
            .iter()
            .any(|(i, w)| *i == 2 && w.contains("held back")));
    }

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

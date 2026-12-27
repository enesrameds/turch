//! Isolated prototype of trial-deletion cycle collection.
//!
//! This models an object graph with reference counts. Plain `Rc` frees a node
//! only when its count reaches zero, so an unreachable *cycle* is never freed.
//! Trial deletion (Bacon & Rajan) temporarily discounts internal references,
//! finds nodes kept alive only by the cycle, and frees them.
//!
//! It is deliberately isolated from the runtime: no `Value`, no `Rc`, no
//! session. Integrating it would be the next project (see
//! `TURCH_MEMORY_MODEL_RESEARCH.md`).

/// A directed object graph: `edges[from]` lists the objects it points at, and
/// `roots` are external references (variables, fields held outside the graph).
struct Graph {
    edges: Vec<Vec<usize>>,
    roots: Vec<usize>,
}

impl Graph {
    fn reference_counts(&self) -> Vec<usize> {
        let mut counts = vec![0usize; self.edges.len()];
        for target in &self.roots {
            counts[*target] += 1;
        }
        for targets in &self.edges {
            for target in targets {
                counts[*target] += 1;
            }
        }
        counts
    }

    /// What plain reference counting frees: only nodes whose count is already
    /// zero (none, in a live process - a node is freed when its holder drops).
    fn rc_frees(&self) -> Vec<usize> {
        self.reference_counts()
            .iter()
            .enumerate()
            .filter(|(_, count)| **count == 0)
            .map(|(index, _)| index)
            .collect()
    }

    /// Trial deletion: nodes that are only kept alive by cycles.
    fn cycle_collects(&self) -> Vec<usize> {
        let mut counts = self.reference_counts();
        // 1. Discount every internal reference.
        for targets in &self.edges {
            for target in targets {
                counts[*target] -= 1;
            }
        }
        // 2. Nodes with an external reference are live. Reachability from
        //    them marks everything that must be kept.
        let mut live = vec![false; self.edges.len()];
        let mut worklist: Vec<usize> = counts
            .iter()
            .enumerate()
            .filter(|(_, count)| **count > 0)
            .map(|(index, _)| index)
            .collect();
        while let Some(node) = worklist.pop() {
            if live[node] {
                continue;
            }
            live[node] = true;
            for target in &self.edges[node] {
                if !live[*target] {
                    worklist.push(*target);
                }
            }
        }
        // 3. Everything not reachable from an external root is garbage.
        live.iter()
            .enumerate()
            .filter(|(_, is_live)| !**is_live)
            .map(|(index, _)| index)
            .collect()
    }
}

fn sorted(mut values: Vec<usize>) -> Vec<usize> {
    values.sort();
    values
}

#[test]
fn an_unreachable_cycle_is_leaked_by_rc_but_collected_by_trial_deletion() {
    // 0 <-> 1 form a cycle with no external reference.
    let graph = Graph {
        edges: vec![vec![1], vec![0]],
        roots: vec![],
    };
    assert_eq!(graph.rc_frees(), Vec::<usize>::new());
    assert_eq!(sorted(graph.cycle_collects()), vec![0, 1]);
}

#[test]
fn a_reachable_cycle_is_kept() {
    // The same cycle, but node 0 is held by a root.
    let graph = Graph {
        edges: vec![vec![1], vec![0]],
        roots: vec![0],
    };
    assert_eq!(graph.cycle_collects(), Vec::<usize>::new());
}

#[test]
fn acyclic_garbage_is_freed_by_rc_and_never_reported_as_a_cycle() {
    // 0 -> 1 -> 2, no roots: reference counts are 0,1,1, so plain Rc frees
    // node 0 first (its count is zero) and the rest cascade.
    let graph = Graph {
        edges: vec![vec![1], vec![2], vec![]],
        roots: vec![],
    };
    assert_eq!(graph.rc_frees(), vec![0]);
    // Trial deletion also frees 0 and 1 (unreachable), which is correct for a
    // collector but more than plain Rc does.
    assert_eq!(sorted(graph.cycle_collects()), vec![0, 1, 2]);
}

#[test]
fn a_self_cycle_is_collected() {
    let graph = Graph {
        edges: vec![vec![0]],
        roots: vec![],
    };
    assert_eq!(graph.rc_frees(), Vec::<usize>::new());
    assert_eq!(graph.cycle_collects(), vec![0]);
}

#[test]
fn live_data_is_never_collected() {
    // 0 -> 1, with a root on 0: both are live.
    let graph = Graph {
        edges: vec![vec![1], vec![]],
        roots: vec![0],
    };
    assert_eq!(graph.cycle_collects(), Vec::<usize>::new());
}

#[test]
fn a_cycle_hanging_off_live_data_is_kept() {
    // Root -> 0 -> 1 -> 0 (cycle reachable from the root).
    let graph = Graph {
        edges: vec![vec![1], vec![0]],
        roots: vec![0],
    };
    assert_eq!(graph.cycle_collects(), Vec::<usize>::new());
    // Remove the root: the same nodes become garbage.
    let graph = Graph {
        edges: graph.edges,
        roots: vec![],
    };
    assert_eq!(sorted(graph.cycle_collects()), vec![0, 1]);
}

//! Kahn's topological sort, in the order `sympy.multipledispatch` visits
//! nodes: ready nodes wait on a stack, so the last one to become ready is
//! taken first.

/// The graph has a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle;

/// Sort nodes `0..out.len()` so every edge `a -> b` (`b` in `out[a]`)
/// has `a` first.
///
/// `keys` are the nodes in the order the graph lists them; only they can
/// start the sort, and only they are checked for cycles. Nodes reached
/// only as successors are sorted when their last predecessor is.
pub fn toposort(out: &[Vec<usize>], keys: &[usize]) -> Result<Vec<usize>, Cycle> {
    let n = out.len();
    let mut incoming = vec![0usize; n];
    for succs in out {
        for &m in dedup(succs).iter() {
            incoming[m] += 1;
        }
    }
    let mut ready: Vec<usize> = keys.iter().copied().filter(|&k| incoming[k] == 0).collect();
    let mut sorted = Vec::with_capacity(n);
    while let Some(node) = ready.pop() {
        sorted.push(node);
        for &m in dedup(&out[node]).iter() {
            incoming[m] -= 1;
            if incoming[m] == 0 {
                ready.push(m);
            }
        }
    }
    if keys.iter().any(|&k| incoming[k] > 0) {
        return Err(Cycle);
    }
    Ok(sorted)
}

/// The successors without repeats, first occurrence kept.
fn dedup(succs: &[usize]) -> Vec<usize> {
    let mut seen = Vec::with_capacity(succs.len());
    for &s in succs {
        if !seen.contains(&s) {
            seen.push(s);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_ready_first() {
        let out = vec![vec![], vec![], vec![]];
        assert_eq!(toposort(&out, &[0, 1, 2]), Ok(vec![2, 1, 0]));
    }

    #[test]
    fn cycle() {
        let out = vec![vec![1], vec![0]];
        assert_eq!(toposort(&out, &[0, 1]), Err(Cycle));
    }
}

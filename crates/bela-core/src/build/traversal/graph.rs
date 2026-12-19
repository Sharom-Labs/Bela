//! Graph algorithms of `sympy.utilities.iterables` over expressions, which
//! the ODE systems solver and the Markov chains use.

use crate::expr::Expr;

/// `_strongly_connected_components(V, Gmap)` (Tarjan's algorithm, the
/// components in reverse topological order).
pub fn strongly_connected_components(v: &[Expr], edges: &[(Expr, Expr)]) -> Vec<Vec<Expr>> {
    let n = v.len();
    let idx = |x: &Expr| v.iter().position(|y| y == x).unwrap();
    let mut gmap: Vec<Vec<usize>> = vec![vec![]; n];
    for (a, b) in edges {
        gmap[idx(a)].push(idx(b));
    }
    let mut lowlink: Vec<Option<usize>> = vec![None; n];
    let mut indices: Vec<Option<usize>> = vec![None; n];
    let mut stack: Vec<usize> = vec![];
    let mut callstack: Vec<(usize, usize)> = vec![];
    let mut components: Vec<Vec<Expr>> = vec![];
    for s in 0..n {
        if indices[s].is_some() {
            continue;
        }
        // start(s)
        let index = stack.len();
        indices[s] = Some(index);
        lowlink[s] = Some(index);
        stack.push(s);
        callstack.push((s, 0));
        while let Some(&(v1, pos)) = callstack.last() {
            if pos >= gmap[v1].len() {
                // finish(v1)
                if lowlink[v1] == indices[v1] {
                    let mut comp = vec![];
                    loop {
                        let w = stack.pop().unwrap();
                        comp.push(w);
                        if w == v1 {
                            break;
                        }
                    }
                    comp.reverse();
                    components.push(comp.into_iter().map(|i| v[i].clone()).collect());
                }
                let (v2, _) = callstack.pop().unwrap();
                if let Some(&(p, _)) = callstack.last() {
                    lowlink[p] = Some(lowlink[p].unwrap().min(lowlink[v2].unwrap()));
                }
                continue;
            }
            callstack.last_mut().unwrap().1 += 1;
            let v2 = gmap[v1][pos];
            if indices[v2].is_none() {
                let index = stack.len();
                indices[v2] = Some(index);
                lowlink[v2] = Some(index);
                stack.push(v2);
                callstack.push((v2, 0));
            } else if stack.contains(&v2) {
                lowlink[v1] = Some(lowlink[v1].unwrap().min(indices[v2].unwrap()));
            }
        }
    }
    components
}

//! The graph of a square matrix's stored entries: its strongly connected
//! components (`strongly_connected_components`, which the determinant,
//! eigenvalues and charpoly split blocks by) and connected components
//! (`sympy/matrices/graph.py`, `sympy/utilities/iterables.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, stored};

/// `_strongly_connected_components(V, Gmap)`: Tarjan's algorithm without
/// recursion, components in reverse topological order.
fn tarjan(n: usize, gmap: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut lowlink = vec![0usize; n];
    let mut index: Vec<Option<usize>> = vec![None; n];
    let mut stack: Vec<usize> = Vec::new();
    let mut on_stack = vec![false; n];
    let mut callstack: Vec<(usize, usize)> = Vec::new();
    let mut components = Vec::new();
    for v in 0..n {
        if index[v].is_some() {
            continue;
        }
        let start = |v: usize,
                     index: &mut Vec<Option<usize>>,
                     lowlink: &mut Vec<usize>,
                     stack: &mut Vec<usize>,
                     on_stack: &mut Vec<bool>,
                     callstack: &mut Vec<(usize, usize)>| {
            let i = stack.len();
            index[v] = Some(i);
            lowlink[v] = i;
            stack.push(v);
            on_stack[v] = true;
            callstack.push((v, 0));
        };
        start(
            v,
            &mut index,
            &mut lowlink,
            &mut stack,
            &mut on_stack,
            &mut callstack,
        );
        while let Some(&(v1, pos)) = callstack.last() {
            if pos == gmap[v1].len() {
                // finish(v1)
                if lowlink[v1] == index[v1].unwrap() {
                    let mut component = vec![];
                    loop {
                        let w = stack.pop().unwrap();
                        on_stack[w] = false;
                        component.push(w);
                        if w == v1 {
                            break;
                        }
                    }
                    component.reverse();
                    components.push(component);
                }
                let (v2, _) = callstack.pop().unwrap();
                if let Some(&(v1, _)) = callstack.last() {
                    lowlink[v1] = lowlink[v1].min(lowlink[v2]);
                }
                continue;
            }
            callstack.last_mut().unwrap().1 += 1;
            let v2 = gmap[v1][pos];
            if index[v2].is_none() {
                start(
                    v2,
                    &mut index,
                    &mut lowlink,
                    &mut stack,
                    &mut on_stack,
                    &mut callstack,
                );
            } else if on_stack[v2] {
                lowlink[v1] = lowlink[v1].min(index[v2].unwrap());
            }
        }
    }
    components
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GraphContext {
    /// `M.strongly_connected_components()` (`SDM.scc`: Tarjan's algorithm
    /// over the stored entries of each row).
    fn matrix_scc(&self, m: &Matrix) -> MResult<Vec<Vec<usize>>>;
    /// `M.connected_components()`: the strongly connected components of the
    /// undirected graph of the stored entries (each edge both ways, in
    /// the order of the sorted keys).
    fn matrix_connected_components(&self, m: &Matrix) -> MResult<Vec<Vec<usize>>>;
}

impl GraphContext for crate::Context {
    fn matrix_scc(&self, m: &Matrix) -> MResult<Vec<Vec<usize>>> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        let gmap: Vec<Vec<usize>> = (0..m.rows)
            .map(|i| (0..m.cols).filter(|&j| stored(m.get(i, j))).collect())
            .collect();
        Ok(tarjan(m.rows, &gmap))
    }
    fn matrix_connected_components(&self, m: &Matrix) -> MResult<Vec<Vec<usize>>> {
        let mut gmap: Vec<Vec<usize>> = vec![vec![]; m.rows];
        for i in 0..m.rows {
            for j in 0..m.cols {
                if stored(m.get(i, j)) {
                    if j >= m.rows {
                        return Err(MatrixError::Index(format!("{j}")));
                    }
                    gmap[i].push(j);
                    gmap[j].push(i);
                }
            }
        }
        Ok(tarjan(m.rows, &gmap))
    }
}

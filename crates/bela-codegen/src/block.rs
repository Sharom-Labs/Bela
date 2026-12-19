//! `CodeBlock`: its assignments' left- and right-hand sides, free symbols
//! and `topological_sort`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::token::{CgError, CgResult};
use super::{CodegenClass, codegen_class};
use crate::Error;
use crate::expr::{Context, Expr};

/// The `(lhs, rhs)` of the `Assignment`s among `args` (augmented
/// assignments aren't `Assignment`s).
pub fn assignments(args: &[Expr]) -> Vec<(Expr, Expr)> {
    args.iter()
        .filter(|a| codegen_class(a) == Some(CodegenClass::Assignment))
        .map(|a| (a.args()[0].clone(), a.args()[1].clone()))
        .collect()
}

/// `CodeBlock.left_hand_sides`.
pub fn left_hand_sides(ctx: &Context, block: &Expr) -> Expr {
    ctx.tuple_(assignments(block.args()).into_iter().map(|p| p.0).collect())
}

/// `CodeBlock.right_hand_sides`.
pub fn right_hand_sides(ctx: &Context, block: &Expr) -> Expr {
    ctx.tuple_(assignments(block.args()).into_iter().map(|p| p.1).collect())
}

/// SymPy's `topological_sort((V, E))` of the vertices `0..n` with the
/// edges `edges` (duplicates allowed), ties broken by the vertex number.
pub fn topological_sort(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    let mut e: Vec<(usize, usize)> = edges.to_vec();
    let mut s: Vec<usize> = (0..n).filter(|v| !e.iter().any(|(_, u)| u == v)).collect();
    // `sorted(S, reverse=True)`, popped from the end.
    s.sort_unstable_by(|a, b| b.cmp(a));
    let mut out = Vec::with_capacity(n);
    while let Some(node) = s.pop() {
        out.push(node);
        for (u, v) in e.clone() {
            if u != node {
                continue;
            }
            if let Some(i) = e.iter().position(|x| *x == (u, v)) {
                e.remove(i);
            }
            if e.iter().any(|(_, w)| *w == v) {
                continue;
            }
            match s.iter().position(|x| v > *x) {
                Some(i) => s.insert(i, v),
                None => s.push(v),
            }
        }
    }
    e.is_empty().then_some(out)
}

/// `CodeBlock.topological_sort(assignments)`: the assignments ordered so
/// that each variable is assigned before it is used.
pub fn topological_sort_block(ctx: &Context, items: &[Expr]) -> CgResult<Expr> {
    if !items
        .iter()
        .all(|i| codegen_class(i) == Some(CodegenClass::Assignment))
    {
        return Err(CgError::Core(Error::NotImplemented(
            "CodeBlock.topological_sort only supports Assignments".into(),
        )));
    }
    let mut edges = vec![];
    for (j, dst) in items.iter().enumerate() {
        let rhs = &dst.args()[1];
        for s in ctx.free_symbols(rhs) {
            for (i, src) in items.iter().enumerate() {
                if src.args()[0] == s {
                    edges.push((i, j));
                }
            }
        }
    }
    let order = topological_sort(items.len(), &edges)
        .ok_or_else(|| CgError::Core(Error::InvalidArgument("cycle detected".into())))?;
    Ok(ctx.codegen(
        CodegenClass::CodeBlock,
        order.into_iter().map(|i| items[i].clone()).collect(),
    ))
}

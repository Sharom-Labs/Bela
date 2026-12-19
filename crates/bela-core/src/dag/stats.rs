//! Expression statistics: operation counts on the DAG and on the equivalent
//! tree, computed in time proportional to the DAG.

use std::collections::BTreeMap;

use crate::expr::{Expr, Func, Node};
use crate::traverse::post_order;

/// An operation kind, for counting.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Op {
    Add,
    Mul,
    Pow,
    Func(Func),
    /// An application of a user-defined function.
    UserFunction,
}

impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Op::Add => "Add",
            Op::Mul => "Mul",
            Op::Pow => "Pow",
            Op::Func(f) => f.name(),
            Op::UserFunction => "Function",
        }
    }

    fn of(node: &Node) -> Option<Op> {
        match node {
            Node::Add(_) => Some(Op::Add),
            Node::Mul(_) => Some(Op::Mul),
            Node::Pow(_) => Some(Op::Pow),
            Node::Func(f, _) => Some(Op::Func(*f)),
            Node::Apply(..) => Some(Op::UserFunction),
            _ => None,
        }
    }

    /// Scalar operations performed by one node with `arity` arguments: an
    /// n-ary sum or product does n-1 binary operations; everything else 1.
    pub fn binary_ops(self, arity: usize) -> u64 {
        match self {
            Op::Add | Op::Mul => arity.saturating_sub(1) as u64,
            _ => 1,
        }
    }
}

/// Counts for one `(operation, arity)` pair.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Count {
    /// Distinct nodes in the DAG.
    pub dag: u64,
    /// Occurrences in the equivalent tree, saturating at `u128::MAX`.
    pub tree: u128,
}

/// Statistics for a set of root expressions.
#[derive(Clone, Default, Debug)]
pub struct Stats {
    /// Counts keyed by operation and arity.
    pub ops: BTreeMap<(Op, usize), Count>,
    /// Distinct nodes, including leaves.
    pub dag_nodes: u64,
    /// Nodes in the equivalent tree, including leaves (saturating).
    pub tree_nodes: u128,
}

impl Stats {
    /// Total scalar operations in the DAG (each shared node counted once).
    pub fn dag_ops(&self) -> u64 {
        self.ops
            .iter()
            .map(|(&(op, n), c)| op.binary_ops(n) * c.dag)
            .sum()
    }

    /// Total scalar operations in the tree (saturating).
    pub fn tree_ops(&self) -> u128 {
        self.ops.iter().fold(0u128, |acc, (&(op, n), c)| {
            acc.saturating_add(c.tree.saturating_mul(op.binary_ops(n) as u128))
        })
    }

    /// Weighted operation count of the DAG, with a weight per operation
    /// (operations missing from `weight` count as 1).
    pub fn weighted_dag_ops(&self, weight: impl Fn(Op) -> f64) -> f64 {
        self.ops
            .iter()
            .map(|(&(op, n), c)| weight(op) * (op.binary_ops(n) * c.dag) as f64)
            .sum()
    }

    /// Per-operation totals `(op, dag_ops, tree_ops)`.
    pub fn by_op(&self) -> Vec<(Op, u64, u128)> {
        let mut out: BTreeMap<Op, (u64, u128)> = BTreeMap::new();
        for (&(op, n), c) in &self.ops {
            let e = out.entry(op).or_default();
            e.0 += op.binary_ops(n) * c.dag;
            e.1 =
                e.1.saturating_add(c.tree.saturating_mul(op.binary_ops(n) as u128));
        }
        out.into_iter().map(|(op, (d, t))| (op, d, t)).collect()
    }
}

/// Compute statistics for `roots`.
pub fn stats(roots: &[Expr]) -> Stats {
    let order = post_order(roots);
    // Occurrence counts in the tree: each root occurrence counts once, and each
    // node passes its count to every argument position. Visit parents first.
    let mut occ: crate::hash::ExprMap<u128> = crate::hash::ExprMap::default();
    for r in roots {
        let e = occ.entry(r.clone()).or_insert(0);
        *e = e.saturating_add(1);
    }
    let mut s = Stats {
        dag_nodes: order.len() as u64,
        ..Stats::default()
    };
    for e in order.iter().rev() {
        let n = occ.get(e).copied().unwrap_or(0);
        s.tree_nodes = s.tree_nodes.saturating_add(n);
        for a in e.args() {
            let c = occ.entry(a.clone()).or_insert(0);
            *c = c.saturating_add(n);
        }
        if let Some(op) = Op::of(e.node()) {
            let c = s.ops.entry((op, e.args().len())).or_default();
            c.dag += 1;
            c.tree = c.tree.saturating_add(n);
        }
    }
    s
}

#[cfg(test)]
#[path = "stats/tests.rs"]
mod tests;

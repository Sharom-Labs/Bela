//! A mutable operation graph used for code generation, and n-ary common
//! subexpression elimination on it.
//!
//! Canonical expressions flatten sums and products, so a product such as
//! `5*a` that's used in several places disappears into each parent
//! (`5*a*cos(q)`, `5*a*sin(q)`, ...) and gets recomputed in each. N-ary CSE
//! finds argument pairs shared by several sums or several products and
//! extracts each one into its own node, greedily, most frequent pair first.
//! Larger shared subsets are built up from successive pairs. This works on
//! its own graph, not on canonical expressions, because the result (products
//! nested in products) isn't canonical.

use std::collections::{BinaryHeap, HashMap, HashSet};

use bela_core::hash::ExprMap;
use bela_core::traverse::post_order;
use bela_core::{Expr, Func, Node};

pub(crate) type Id = usize;

/// Sums and products with more arguments than this don't take part in n-ary
/// CSE, since enumerating their argument pairs costs O(n²).
const MAX_PAIR_ARGS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Assoc {
    Add,
    Mul,
}

#[derive(Clone, Debug)]
pub(crate) enum Op {
    /// A number, symbol or special value.
    Leaf(Expr),
    Assoc(Assoc),
    Pow,
    Func(Func),
    /// Same value as its single argument (left behind by CSE).
    Alias,
}

#[derive(Clone, Debug)]
pub(crate) struct GNode {
    pub op: Op,
    pub args: Vec<Id>,
}

/// Nodes in topological order (arguments before users), plus root ids.
#[derive(Clone, Debug)]
pub(crate) struct Graph {
    pub nodes: Vec<GNode>,
    pub roots: Vec<Id>,
}

impl Graph {
    pub fn from_exprs(roots: &[Expr]) -> Graph {
        let mut index: ExprMap<Id> = ExprMap::default();
        let mut nodes = Vec::new();
        for e in post_order(roots) {
            let args = e.args().iter().map(|a| index[a]).collect();
            let op = match e.node() {
                Node::Add(_) => Op::Assoc(Assoc::Add),
                Node::Mul(_) => Op::Assoc(Assoc::Mul),
                Node::Pow(_) => Op::Pow,
                Node::Func(f, _) => Op::Func(*f),
                _ => Op::Leaf(e.clone()),
            };
            index.insert(e, nodes.len());
            nodes.push(GNode { op, args });
        }
        let roots = roots.iter().map(|r| index[r]).collect();
        Graph { nodes, roots }
    }

    /// Follow aliases.
    pub fn resolve(&self, mut id: Id) -> Id {
        while matches!(self.nodes[id].op, Op::Alias) {
            id = self.nodes[id].args[0];
        }
        id
    }

    pub fn leaf(&self, id: Id) -> Option<&Expr> {
        match &self.nodes[self.resolve(id)].op {
            Op::Leaf(e) => Some(e),
            _ => None,
        }
    }

    /// Ids in an order where arguments come before users. New nodes from CSE
    /// are appended, so plain index order no longer works.
    pub fn topo_order(&self) -> Vec<Id> {
        let mut seen = vec![false; self.nodes.len()];
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<(Id, bool)> = self.roots.iter().rev().map(|&r| (r, false)).collect();
        while let Some((n, expanded)) = stack.pop() {
            if expanded {
                out.push(n);
                continue;
            }
            if seen[n] {
                continue;
            }
            seen[n] = true;
            stack.push((n, true));
            for &a in self.nodes[n].args.iter().rev() {
                if !seen[a] {
                    stack.push((a, false));
                }
            }
        }
        out
    }

    /// Whether `id` may take part in a pair. A product's `-1` coefficient is
    /// left alone, because lowering turns it into a free subtraction.
    fn pairable(&self, kind: Assoc, id: Id) -> bool {
        !(kind == Assoc::Mul
            && self
                .leaf(id)
                .and_then(Expr::as_number)
                .is_some_and(|n| n.is_minus_one()))
    }

    /// Greedy pairwise n-ary CSE. Returns the number of pairs extracted.
    pub fn nary_cse(&mut self) -> usize {
        type Key = (Assoc, Id, Id);
        let key = |k: Assoc, a: Id, b: Id| -> Key { if a <= b { (k, a, b) } else { (k, b, a) } };
        let mut pairs: HashMap<Key, HashSet<Id>> = HashMap::new();
        for n in 0..self.nodes.len() {
            let Op::Assoc(k) = self.nodes[n].op else {
                continue;
            };
            let args: Vec<Id> = self.nodes[n]
                .args
                .iter()
                .copied()
                .filter(|&a| self.pairable(k, a))
                .collect();
            if args.len() > MAX_PAIR_ARGS {
                continue;
            }
            for i in 0..args.len() {
                for j in i + 1..args.len() {
                    pairs.entry(key(k, args[i], args[j])).or_default().insert(n);
                }
            }
        }
        // Max-heap of (count, reversed key for deterministic tie-breaking).
        let mut heap: BinaryHeap<(usize, std::cmp::Reverse<Key>)> = pairs
            .iter()
            .filter(|(_, s)| s.len() >= 2)
            .map(|(&k, s)| (s.len(), std::cmp::Reverse(k)))
            .collect();
        let mut extracted = 0;
        while let Some((count, std::cmp::Reverse(k))) = heap.pop() {
            let Some(users) = pairs.get(&k) else { continue };
            if users.len() != count {
                if users.len() >= 2 {
                    heap.push((users.len(), std::cmp::Reverse(k)));
                }
                continue;
            }
            let (kind, a, b) = k;
            let mut users: Vec<Id> = users.iter().copied().collect();
            users.sort_unstable();
            // Reuse an existing node that is exactly `a ∘ b`, else make one.
            let exact = users
                .iter()
                .copied()
                .find(|&n| self.nodes[n].args.len() == 2);
            let p = exact.unwrap_or_else(|| {
                self.nodes.push(GNode {
                    op: Op::Assoc(kind),
                    args: vec![a, b],
                });
                self.nodes.len() - 1
            });
            for n in users {
                if n == p {
                    continue;
                }
                let args = std::mem::take(&mut self.nodes[n].args);
                let mut rest = Vec::with_capacity(args.len() - 1);
                let (mut took_a, mut took_b) = (false, false);
                for x in args {
                    if !took_a && x == a {
                        took_a = true;
                    } else if !took_b && x == b {
                        took_b = true;
                    } else {
                        rest.push(x);
                    }
                }
                // Unregister this node's pairs that involve a or b.
                for &c in &rest {
                    if self.pairable(kind, c) {
                        for x in [a, b] {
                            if let Some(s) = pairs.get_mut(&key(kind, x, c)) {
                                s.remove(&n);
                            }
                        }
                    }
                }
                if let Some(s) = pairs.get_mut(&k) {
                    s.remove(&n);
                }
                // Register pairs with the new node.
                for &c in &rest {
                    if self.pairable(kind, c) {
                        let s = pairs.entry(key(kind, p, c)).or_default();
                        s.insert(n);
                        if s.len() >= 2 {
                            heap.push((s.len(), std::cmp::Reverse(key(kind, p, c))));
                        }
                    }
                }
                if rest.is_empty() {
                    self.nodes[n] = GNode {
                        op: Op::Alias,
                        args: vec![p],
                    };
                } else {
                    rest.push(p);
                    self.nodes[n].args = rest;
                }
            }
            pairs.remove(&k);
            extracted += 1;
        }
        extracted
    }
}

#[cfg(test)]
#[path = "graph/tests.rs"]
mod tests;

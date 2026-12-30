//! Results of a recursive walk, remembered per node.
//!
//! A recursion over `e.args()` visits a shared subexpression once per
//! occurrence, which is exponential in the depth of an expression with many
//! shared parts. Keeping each node's result makes it visit every distinct node
//! once. Most expressions are small, so nothing is kept until the walk has
//! seen some nodes: those walks pay a counter only.

use crate::expr::{Expr, dummy_count};
use crate::hash::MixBuildHasher;
use std::collections::HashMap;

/// The nodes a walk visits before it starts to remember.
pub const FREE_VISITS: u32 = 48;

/// What a walk found for each node, by the node's identity.
#[derive(Debug)]
pub struct PerNode<V> {
    visits: u32,
    /// The key's expression keeps its address from being used again.
    found: HashMap<usize, (Expr, V), MixBuildHasher>,
}

impl<V> Default for PerNode<V> {
    fn default() -> Self {
        PerNode {
            visits: 0,
            found: HashMap::default(),
        }
    }
}

impl<V: Clone> PerNode<V> {
    /// The value kept for `e`. Counts a visit.
    #[inline]
    pub fn get(&mut self, e: &Expr) -> Option<V> {
        if self.visits < FREE_VISITS {
            self.visits += 1;
            return None;
        }
        self.found.get(&e.id()).map(|(_, v)| v.clone())
    }

    /// Keep `v` for `e`.
    #[inline]
    pub fn keep(&mut self, e: &Expr, v: &V) {
        if self.visits >= FREE_VISITS {
            self.found.insert(e.id(), (e.clone(), v.clone()));
        }
    }
}

impl PerNode<Expr> {
    /// Keep `v` for `e` if it is right for the other occurrences, too: a user
    /// class may answer differently each time, and a result with a Dummy
    /// numbered since `dummies` (a [`dummy_count`]) is its own.
    #[inline]
    pub fn keep_pure(&mut self, e: &Expr, v: &Expr, dummies: u64) {
        if self.visits >= FREE_VISITS
            && !e.has_impure_opaque()
            && (dummy_count() == dummies || !has_dummy(v))
        {
            self.keep(e, v);
        }
    }
}

fn has_dummy(e: &Expr) -> bool {
    crate::traverse::has_where(
        e,
        |n| matches!(n.node(), crate::expr::Node::Symbol(s) if s.dummy_index().is_some()),
    )
}

/// The number of subexpressions satisfying `p`, with repeats (at most
/// `usize::MAX`).
pub fn count_occurrences(e: &Expr, p: &impl Fn(&Expr) -> bool) -> usize {
    fn count(e: &Expr, p: &impl Fn(&Expr) -> bool, known: &mut PerNode<usize>) -> usize {
        let own = usize::from(p(e));
        if e.args().is_empty() {
            return own;
        }
        if let Some(n) = known.get(e) {
            return n;
        }
        let args = e.args().iter();
        let n = args.fold(own, |n, a| n.saturating_add(count(a, p, known)));
        known.keep(e, &n);
        n
    }
    count(e, p, &mut PerNode::default())
}

/// Whether `p` holds for `e` and all its subexpressions.
pub fn holds_throughout(e: &Expr, p: &impl Fn(&Expr) -> bool) -> bool {
    fn holds(e: &Expr, p: &impl Fn(&Expr) -> bool, known: &mut PerNode<()>) -> bool {
        if !p(e) {
            return false;
        }
        if e.args().is_empty() || known.get(e).is_some() {
            return true;
        }
        let all = e.args().iter().all(|a| holds(a, p, known));
        if all {
            known.keep(e, &());
        }
        all
    }
    holds(e, p, &mut PerNode::default())
}

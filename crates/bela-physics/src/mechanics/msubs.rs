//! `msubs(expr, sub_dict)` of `sympy.physics.mechanics.functions` (without
//! `smart`): `_crawl(expr, _sub_func, sub_dict)`, a substitution that
//! never enters a derivative.
//!
//! SymPy's `_crawl` walks the expression as a tree, so a subexpression
//! shared by many parents is substituted once per path to it; on the large
//! Jacobians of a linearisation that is most of the work. [`Crawl`] walks
//! the shared graph instead: each distinct subexpression is substituted
//! and rebuilt once, however many parents (or matrix entries) share it.
//! Rebuilding is a pure function of a node and its new arguments, so the
//! result is the tree walk's.
#[cfg(test)]
mod tests;

use crate::hash::{ExprMap, ExprSet};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Expr, Node, Result};

/// Whether `func(*args)` of the node `e` (its own head, not its
/// arguments) is exactly its native rebuild: numbers, plain symbols, the
/// arithmetic, built-in and undefined functions. Derivatives are barriers,
/// never entered.
fn native_head(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(Compound::Derivative, _) => true,
        Node::Number(_) | Node::Special(_) => true,
        Node::Add(_) | Node::Mul(_) | Node::Func(..) | Node::Pow(_) => true,
        Node::Symbol(s) => s.subclass().is_none(),
        Node::Apply(h, _) => h.is_undefined() && h.def().is_none() && h.base().is_none(),
        _ => false,
    }
}

/// Whether every node of `e` is one [`native_head`] accepts: a key the
/// engine can look up exactly as a Python dictionary would.
pub fn native_nodes(e: &Expr) -> bool {
    fn walk(e: &Expr, seen: &mut ExprSet) -> bool {
        if !seen.insert(e.clone()) {
            return true;
        }
        // A derivative's `(variable, count)` pairs are plain Tuples.
        (native_head(e) || matches!(e.node(), Node::Compound(Compound::Tuple, _)))
            && e.args().iter().all(|a| walk(a, seen))
    }
    walk(e, &mut ExprSet::default())
}

/// `_crawl(_, _sub_func, map)` over a shared expression graph, remembering
/// each distinct subexpression's image across calls: substituting into
/// every entry of a matrix through one `Crawl` rebuilds a subexpression
/// the entries share once.
pub struct Crawl {
    map: ExprMap<Expr>,
    memo: ExprMap<Expr>,
    /// Nodes whose image the engine can't build as SymPy does.
    foreign: ExprSet,
}

impl Crawl {
    pub fn new(map: ExprMap<Expr>) -> Self {
        Self {
            map,
            memo: ExprMap::default(),
            foreign: ExprSet::default(),
        }
    }

    /// The substitution map.
    pub fn map(&self) -> &ExprMap<Expr> {
        &self.map
    }

    /// `_crawl(e, _sub_func, map)`: a node in the map is replaced, atoms
    /// and derivatives are kept, and every other node is rebuilt from its
    /// substituted arguments (`e.func(*args)`). `None` when a node it would
    /// rebuild is not one the engine rebuilds as SymPy's `func(*args)`
    /// does (a class defined in Python, say), or a rebuild fails: the
    /// caller crawls those its own way.
    pub fn apply(&mut self, e: &Expr) -> Option<Expr> {
        // The memo holds only native nodes outside the map.
        if let Some(v) = self.memo.get(e) {
            return Some(v.clone());
        }
        // A class defined in Python may answer `expr in sub_dict` its own
        // way (its `__eq__`, `__hash__`): only native nodes are looked up.
        // A derivative is never entered, so its own lookup must be exact.
        let barrier = matches!(e.node(), Node::Compound(Compound::Derivative, _));
        if !native_head(e) || self.foreign.contains(e) || (barrier && !native_nodes(e)) {
            return None;
        }
        if let Some(v) = self.map.get(e) {
            return Some(v.clone());
        }
        let image = if barrier || e.args().is_empty() {
            Some(e.clone())
        } else {
            self.rebuild(e)
        };
        if let Some(v) = &image {
            self.memo.insert(e.clone(), v.clone());
        } else {
            self.foreign.insert(e.clone());
        }
        image
    }

    fn rebuild(&mut self, e: &Expr) -> Option<Expr> {
        let args = e.args();
        let mut images = Vec::with_capacity(args.len());
        for a in args.iter() {
            images.push(self.apply(a)?);
        }
        e.context().rebuild(e.node(), images).ok()
    }

    /// [`Crawl::apply`] for an expression whose nodes are all the engine's
    /// own: every rebuilt node is SymPy's `func(*args)`, and a failing
    /// rebuild is the error SymPy raises.
    pub fn apply_native(&mut self, e: &Expr) -> Result<Expr> {
        if let Some(v) = self.map.get(e) {
            return Ok(v.clone());
        }
        if e.args().is_empty() || matches!(e.node(), Node::Compound(Compound::Derivative, _)) {
            return Ok(e.clone());
        }
        if let Some(v) = self.memo.get(e) {
            return Ok(v.clone());
        }
        let args = e
            .args()
            .iter()
            .map(|a| self.apply_native(a))
            .collect::<Result<Vec<_>>>()?;
        let r = e.context().rebuild(e.node(), args)?;
        self.memo.insert(e.clone(), r.clone());
        Ok(r)
    }
}

/// `msubs(e, map)` of an expression, `None` when a node it would rebuild
/// is not one the engine rebuilds as SymPy's `func(*args)` does (a class
/// defined in Python, say), or a rebuild fails: the caller crawls those.
pub fn msubs(e: &Expr, map: &ExprMap<Expr>) -> Option<Expr> {
    Crawl::new(map.clone()).apply(e)
}

/// [`msubs`] of several expressions (a Matrix's entries, say), sharing
/// the work on their common parts; `None` as for [`msubs`] of any.
pub fn msubs_many(es: &[Expr], map: &ExprMap<Expr>) -> Option<Vec<Expr>> {
    let mut crawl = Crawl::new(map.clone());
    es.iter().map(|e| crawl.apply(e)).collect()
}

/// `msubs(e, map)` of an expression whose nodes are all the engine's own
/// (no class defined in Python): every rebuilt node is SymPy's
/// `func(*args)`.
pub fn msubs_native(e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
    Crawl::new(map.clone()).apply_native(e)
}

/// [`msubs_native`] of several expressions, sharing the work on their
/// common parts.
pub fn msubs_native_many(es: &[Expr], map: &ExprMap<Expr>) -> Result<Vec<Expr>> {
    let mut crawl = Crawl::new(map.clone());
    es.iter().map(|e| crawl.apply_native(e)).collect()
}

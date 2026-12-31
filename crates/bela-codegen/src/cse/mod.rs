//! Common subexpression elimination, SymPy's `cse`
//! (`sympy/simplify/cse_main.py`).
//!
//! - [`opt`]: `opt_cse`, the substitutions that expose more common
//!   subexpressions (negated sums, inverse powers, the commutative part of
//!   products), with the unevaluated sums and products they build.
//! - [`matching`]: `match_common_args` and its `FuncArgTracker`: argument
//!   subsets shared by several sums or products.
//! - [`tree`]: `tree_cse`, the repeated subexpressions and the rebuilt
//!   expressions.
//! - [`postprocess`]: `reps_toposort`, `cse_separate` and
//!   `cse_release_variables`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

mod matching;
mod opt;
pub mod postprocess;
mod tree;

use bela_core::{Expr, Node, Result};
use std::cell::RefCell;

pub use opt::{Opt, Uneval, UnevalFunc, Val, opt_cse};
pub use tree::tree_cse;

/// `(symbol, expr)` pairs, in order.
pub type Replacements = Vec<(Expr, Expr)>;

/// Result of [`cse`]: `replacements` define new symbols in order (each may
/// use earlier ones), and `reduced` are the roots rewritten in terms of them.
#[derive(Clone, Debug)]
pub struct Cse {
    pub replacements: Vec<(Expr, Expr)>,
    pub reduced: Vec<Expr>,
}

/// The options of [`cse_with`] (SymPy's `order` and `ignore`).
#[derive(Clone, Debug)]
pub struct CseOptions {
    /// `order='canonical'` (true) or `order='none'`: whether the arguments
    /// of sums and products are visited in `ordered` order when the
    /// expressions are rebuilt.
    pub canonical: bool,
    /// Substitutions containing any of these symbols are not made.
    pub ignore: Vec<Expr>,
}

impl Default for CseOptions {
    fn default() -> Self {
        CseOptions {
            canonical: true,
            ignore: Vec::new(),
        }
    }
}

/// `cse(roots)` naming the new symbols `{prefix}0`, `{prefix}1`, ...
/// (SymPy's `numbered_symbols(prefix)`), skipping names used in `roots`.
pub fn cse(roots: &[Expr], prefix: &str) -> Result<Cse> {
    let Some(first) = roots.first() else {
        return Ok(Cse {
            replacements: Vec::new(),
            reduced: Vec::new(),
        });
    };
    let ctx = first.context();
    let mut next = 0usize;
    let mut symbols = || {
        let s = ctx.symbol(&format!("{prefix}{next}"));
        next += 1;
        Ok(Some(s))
    };
    cse_with(roots, &CseOptions::default(), &mut symbols)
}

thread_local! {
    /// The root and the result of the last [`remember`].
    static LAST: RefCell<Option<(Expr, Cse)>> = const { RefCell::new(None) };
}

/// Keep `cse(&[root], "x")` until the next call, for a caller who is about to
/// ask for it.
pub fn remember(root: Expr, result: Cse) {
    if !root.needs_host() {
        LAST.set(Some((root, result)));
    }
}

/// The kept `cse(roots, "x")`.
pub fn remembered(roots: &[Expr]) -> Option<Cse> {
    let [root] = roots else {
        return None;
    };
    LAST.with_borrow(|last| {
        let (known, result) = last.as_ref()?;
        (known.context().ptr_eq(&root.context()) && known == root).then(|| result.clone())
    })
}

/// Drop the kept result.
pub fn forget() {
    drop(LAST.take());
}

/// SymPy's `opt_cse` and `tree_cse` on `roots`, the new symbols drawn from
/// `symbols` (`None`: exhausted, a `ValueError`).
pub fn cse_with(
    roots: &[Expr],
    options: &CseOptions,
    symbols: &mut dyn FnMut() -> Result<Option<Expr>>,
) -> Result<Cse> {
    let opt = opt_cse(roots)?;
    let (replacements, reduced) =
        tree_cse(roots, symbols, &opt, options.canonical, &options.ignore)?;
    Ok(Cse {
        replacements,
        reduced,
    })
}

/// `expr.is_Atom` (for the node kinds `cse` meets).
pub(crate) fn is_atom(e: &Expr) -> bool {
    use bela_core::Compound;
    bela_core::expr::classes::is_atom(e)
        || matches!(e.node(), Node::Compound(Compound::Predicate(_), _))
        || bela_core::indexed::kind(e).is_some()
}

/// `expr.is_Order`.
pub(crate) fn is_order(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(bela_core::Compound::Order, _))
}

/// The items of `e` when SymPy's `iterable(e)` holds for it (a `Tuple`,
/// a `FiniteSet`, an explicit matrix, ...); `cse` looks into these but
/// never replaces them.
pub(crate) fn iterable_items(e: &Expr) -> Option<Vec<Expr>> {
    use bela_core::Compound as K;
    match e.node() {
        Node::Compound(K::Tuple | K::TupleArg | K::ExprCondPair | K::FiniteSet, a) => {
            Some(a.to_vec())
        }
        Node::Compound(bela_core::matrix_node::DENSE, a) if a.len() == 3 => {
            Some(a[2].args().to_vec())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;

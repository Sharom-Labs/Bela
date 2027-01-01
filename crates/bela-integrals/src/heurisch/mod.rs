//! `heurisch` (`sympy/integrals/heurisch.py`): the heuristic (parallel)
//! Risch algorithm, after Bronstein's "Poor Man's Integrator".
//!
//! The integrand is written as a rational function of its components (the
//! functions, symbols and radicals in it, see [`components`]), each a new
//! variable; an ansatz for the antiderivative (a polynomial over a
//! denominator plus logarithms and arctangents of the irreducible factors
//! of the denominators) is differentiated with the derivation the
//! components define, and its undetermined coefficients come from a linear
//! system.
//!
//! - [`hints`]: the special-function terms `hints=[]` adds;
//! - [`ansatz`]: the splitting of denominators, the candidate and the
//!   linear system ([`linsys`]);
//! - [`grading`]: the part of the candidate that the integrand can need;
//! - [`run`]: the body of `heurisch`, with its retries;
//! - [`wrapper`]: `heurisch_wrapper`, which adds the special cases of the
//!   parameters as a `Piecewise`.
//!
//! Generator numbering determines the polynomial and linear systems. Keep
//! it in structural order, independent of the host's hash seed. For inexact
//! coefficients, preserve the reference rounding and error behavior using
//! the fixed zero-seed structural table order in [`terms`].
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub(crate) mod ansatz;
pub mod bessel;
mod grading;
pub(crate) mod hints;
pub mod linnumer;
pub(crate) mod linsys;
pub(crate) mod modular;
pub(crate) mod run;
mod size;
pub mod terms;
pub(crate) mod wrapper;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::order::ordered;
use crate::rewrite::Target;

/// The optional arguments of `heurisch(f, x, rewrite, hints, mappings,
/// retries, degree_offset, unnecessary_permutations, _try_heurisch)`.
#[derive(Clone, Debug)]
pub struct HeurischOpts {
    pub rewrite: bool,
    /// `None`: no hints; `Some([])`: find special-function terms; else
    /// the given terms.
    pub hints: Option<Vec<Expr>>,
    pub retries: i64,
    pub degree_offset: i64,
    pub try_heurisch: bool,
}

impl Default for HeurischOpts {
    fn default() -> Self {
        HeurischOpts {
            rewrite: false,
            hints: None,
            retries: 3,
            degree_offset: 0,
            try_heurisch: false,
        }
    }
}

/// The permutations of the groups of `(term, variable)` pairs that
/// `heurisch` tries in turn (SymPy's `mappings` generator), shared with its
/// retries.
#[derive(Clone)]
pub(crate) struct Mappings {
    groups: Vec<Vec<(Expr, Expr)>>,
    /// The next permutation of group indices, `None` when exhausted.
    next: Option<Vec<usize>>,
    /// The problems without a solution so far ([`ansatz::Setup::problem`]). The
    /// order of the replacements matters for few integrands, so the next
    /// mapping mostly gives the same one again.
    unsolved: Vec<Expr>,
}

impl Mappings {
    fn new(groups: Vec<Vec<(Expr, Expr)>>) -> Mappings {
        let next = Some((0..groups.len()).collect());
        Mappings {
            groups,
            next,
            unsolved: vec![],
        }
    }

    /// The next mapping: the groups in the permutation's order, each in
    /// `ordered` order (`itertools.permutations` order).
    fn next_mapping(&mut self) -> Option<Vec<(Expr, Expr)>> {
        let perm = self.next.take()?;
        self.next = next_permutation(&perm);
        let mut out = vec![];
        for &i in &perm {
            out.extend(ordered_pairs(&self.groups[i]));
        }
        Some(out)
    }
}

/// The permutation after `p` in lexicographic order.
fn next_permutation(p: &[usize]) -> Option<Vec<usize>> {
    let mut p = p.to_vec();
    let n = p.len();
    if n < 2 {
        return None;
    }
    let mut i = n - 1;
    while i > 0 && p[i - 1] >= p[i] {
        i -= 1;
    }
    if i == 0 {
        return None;
    }
    let mut j = n - 1;
    while p[j] <= p[i - 1] {
        j -= 1;
    }
    p.swap(i - 1, j);
    p[i..].reverse();
    Some(p)
}

/// `ordered(pairs)` for `(term, variable)` tuples.
fn ordered_pairs(pairs: &[(Expr, Expr)]) -> Vec<(Expr, Expr)> {
    let c = pairs[0].0.context();
    let mut keyed: Vec<Expr> = pairs
        .iter()
        .map(|(a, b)| c.tuple_(vec![a.clone(), b.clone()]))
        .collect();
    ordered(&mut keyed);
    keyed
        .iter()
        .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
        .collect()
}

/// Scope an internal dummy namespace away from every caller-owned Dummy,
/// including Dummies bound inside an operand. The generated names distinguish
/// variables within the scope. A normal fresh Dummy has a process-random
/// base index, which would change canonical product and polynomial ordering.
fn symbol_index(f: &Expr, x: &Expr, opts: &HeurischOpts) -> i64 {
    let roots: Vec<_> = [f, x]
        .into_iter()
        .chain(opts.hints.iter().flatten())
        .cloned()
        .collect();
    let used: std::collections::BTreeSet<_> = crate::traverse::post_order(&roots)
        .iter()
        .filter_map(|e| match e.node() {
            Node::Symbol(s) => s.dummy_index()?.to_i64(),
            _ => None,
        })
        .collect();
    (i64::MIN..0)
        .find(|i| !used.contains(i))
        .expect("a free private dummy index")
}

type Symbols = HashMap<String, (i64, Vec<Expr>)>;

thread_local! {
    /// `_symbols_cache`, keyed by name, with the index of the private scope.
    static SYMBOLS: RefCell<Symbols> = RefCell::new(HashMap::new());
}

/// `DiffCache`: the derivatives of the terms, in `x`.
pub(crate) struct DiffCache {
    pub(crate) x: Expr,
    pub(crate) cache: ExprMap<Expr>,
}

#[cfg(test)]
mod wide_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HeurischContext {
    /// `heurisch_components(f, x)`: the symbols, function applications and
    /// non-integer powers of `f` that depend on `x` (fractional powers with
    /// the smallest positive exponent), in no particular order.
    fn heurisch_components(&self, f: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `heurisch(f, x, hints=hints)` with SymPy's defaults otherwise.
    fn heurisch(&self, f: &Expr, x: &Expr, opts: &HeurischOpts) -> Result<Option<Expr>>;
}

impl HeurischContext for crate::Context {
    fn heurisch_components(&self, f: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut out = vec![];
        self.heurisch_components_into(f, x, &mut out)?;
        Ok(out)
    }
    fn heurisch(&self, f: &Expr, x: &Expr, opts: &HeurischOpts) -> Result<Option<Expr>> {
        self.check_all([f, x])?;
        let run = |f: &Expr| self.heurisch_impl(f, x, opts, symbol_index(f, x, opts), None, vec![]);
        match run(f) {
            // With rounded coefficients a quotient that should be a polynomial
            // is none: the exact numbers have an answer or none.
            Err(Error::Attribute(_)) => {
                let Some(decimals) = crate::decimals::exact(self, f, x) else {
                    return Ok(None);
                };
                let answer = match run(&decimals.exact) {
                    Err(Error::Attribute(_)) => None,
                    answer => answer?,
                };
                let rounded = answer.and_then(|a| decimals.rounded(self, &a));
                Ok(rounded.map(|a| decimals.whole(self, a)))
            }
            answer => answer,
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischContextInternal {
    /// `n` dummies named `name0, name1, ...` in the current private scope.
    fn heurisch_symbols(&self, name: &str, n: usize, index: i64) -> Result<Vec<Expr>>;
    /// `dcache.get_diff(f)`: `cancel(f.diff(x))`, cached.
    fn heurisch_diff(&self, dc: &mut DiffCache, f: &Expr) -> Result<Expr>;
    fn heurisch_components_into(&self, f: &Expr, x: &Expr, out: &mut Vec<Expr>) -> Result<()>;
    /// `f.rewrite(candidates, target)`: only the nodes of the classes
    /// `funcs` rewritten.
    fn rewrite_only(&self, f: &Expr, funcs: &[Func], target: Target) -> Result<Expr>;
}

impl HeurischContextInternal for crate::Context {
    fn heurisch_symbols(&self, name: &str, n: usize, index: i64) -> Result<Vec<Expr>> {
        let mut have = SYMBOLS
            .with_borrow(|s| s.get(name).cloned())
            .filter(|(cached, vars)| *cached == index && vars.first().is_none_or(|d| self.owns(d)))
            .map_or_else(Vec::new, |(_, vars)| vars);
        while have.len() < n {
            let name = format!("{name}{}", have.len());
            have.push(self.dummy_indexed(Some(&name), &[], Some(index.into()))?);
        }
        SYMBOLS.with_borrow_mut(|s| s.insert(name.to_string(), (index, have.clone())));
        have.truncate(n);
        Ok(have)
    }
    fn heurisch_diff(&self, dc: &mut DiffCache, f: &Expr) -> Result<Expr> {
        if let Some(d) = dc.cache.get(f) {
            return Ok(d.clone());
        }
        if let Some((d0, d1, g)) = self.bessel_table_diffs(f) {
            // The derivatives of `f(n, z)` and `f(n - 1, z)` in terms of
            // the pair (`BesselTable`).
            let z = f.args()[1].clone();
            let dz = self.heurisch_diff(dc, &z)?;
            let d = self.m2(&d0, &dz);
            dc.cache.insert(f.clone(), d.clone());
            dc.cache.insert(g, self.m2(&d1, &dz));
            return Ok(d);
        }
        let d = self.mcancel(&self.mdiff(f, &dc.x)?)?;
        dc.cache.insert(f.clone(), d.clone());
        Ok(d)
    }
    fn heurisch_components_into(&self, f: &Expr, x: &Expr, out: &mut Vec<Expr>) -> Result<()> {
        let add = |e: Expr, out: &mut Vec<Expr>| {
            if !out.contains(&e) {
                out.push(e);
            }
        };
        if !self.mfree(f, x) {
            return Ok(());
        }
        match f.node() {
            Node::Symbol(_) => {
                if crate::assume::commutes(f) {
                    add(f.clone(), out);
                }
            }
            Node::Func(..) | Node::Apply(..) | Node::Compound(Compound::Derivative, _) => {
                for g in crate::order::sympy_args(f) {
                    self.heurisch_components_into(&g, x, out)?;
                }
                add(f.clone(), out);
            }
            Node::Pow([base, ex]) => {
                self.heurisch_components_into(base, x, out)?;
                match ex.as_number() {
                    Some(crate::number::Number::Integer(_)) => {}
                    Some(crate::number::Number::Rational(r)) => {
                        let q = self.number(crate::number::Number::Integer(r.denom().clone()));
                        add(self.pow_(base, &self.div_(&self.one(), &q)), out);
                    }
                    _ => {
                        self.heurisch_components_into(ex, x, out)?;
                        add(f.clone(), out);
                    }
                }
            }
            _ => {
                for g in crate::order::sympy_args(f) {
                    self.heurisch_components_into(&g, x, out)?;
                }
            }
        }
        Ok(())
    }
    fn rewrite_only(&self, f: &Expr, funcs: &[Func], target: Target) -> Result<Expr> {
        let args = crate::order::sympy_args(f);
        if args.is_empty() {
            return Ok(f.clone());
        }
        let new: Vec<Expr> = args
            .iter()
            .map(|a| self.rewrite_only(a, funcs, target))
            .collect::<Result<_>>()?;
        if let Node::Func(g, _) = f.node()
            && funcs.contains(g)
            && let Some(r) = self.rewrite_node(f, &new, target)?
        {
            return Ok(r);
        }
        if new == args {
            return Ok(f.clone());
        }
        self.rebuild(f.node(), new)
    }
}

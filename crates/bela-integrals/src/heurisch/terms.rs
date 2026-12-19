//! Reproducible compatibility order for Heurisch with inexact coefficients.
//!
//! SymPy collects the components of the integrand and of their
//! derivatives in a Python `set` and numbers them (`V`) in the order the
//! set iterates, which is the order of its hash table. That order decides
//! the variables, the order of the derivatives and denominators and so the
//! linear system; with inexact coefficients it shows in the result (or in
//! whether a division fails). The table is replayed with SymPy's hashes
//! with fixed, unsalted hashes of the terms' structure, matching the
//! zero-seed reference without inheriting the caller's random hash seed.
//! When a term has no known hash, the caller falls back to `ordered`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_combinatorics::pyset::PySet;

use crate::error::Result;
use crate::expr::{Compound, Expr, Node};

use super::DiffCache;

type ExprSet = PySet<Expr>;

/// `hash(e)` of SymPy's `Basic`, when known.
fn py_hash(e: &Expr) -> Option<i64> {
    crate::python_hash::structural_hash_fixed(e).map(|h| h as i64)
}

/// `{e}` or `set.add(e)`: `None` when the hash is unknown.
fn add(s: &mut ExprSet, e: Expr) -> Option<()> {
    s.add(py_hash(&e)?, e);
    Some(())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischTermsContextInternal {
    /// `components(f, x)` as SymPy builds the set (`result |= ...`,
    /// `result.add(...)`), or `None` without the hashes.
    fn components_set(&self, f: &Expr, x: &Expr) -> Result<Option<ExprSet>>;
    /// `terms` of `heurisch` in the order SymPy's set iterates: the
    /// components of `f`, the hints, then (over a copy) the components of
    /// each term's derivative. `None` when a hash is unknown.
    fn heurisch_terms_set_order(
        &self,
        f: &Expr,
        x: &Expr,
        hints: &Option<Vec<Expr>>,
        dcache: &mut DiffCache,
    ) -> Result<Option<Vec<Expr>>>;
}

impl HeurischTermsContextInternal for crate::Context {
    fn components_set(&self, f: &Expr, x: &Expr) -> Result<Option<ExprSet>> {
        let mut result = ExprSet::new();
        if !self.mfree(f, x) {
            return Ok(Some(result));
        }
        macro_rules! merge {
            ($e:expr) => {
                match self.components_set($e, x)? {
                    Some(s) => result.merge(&s),
                    None => return Ok(None),
                }
            };
        }
        match f.node() {
            Node::Symbol(_) => {
                if crate::assume::commutes(f) && add(&mut result, f.clone()).is_none() {
                    return Ok(None);
                }
            }
            Node::Func(..) | Node::Apply(..) | Node::Compound(Compound::Derivative, _) => {
                for g in crate::order::sympy_args(f) {
                    merge!(&g);
                }
                if add(&mut result, f.clone()).is_none() {
                    return Ok(None);
                }
            }
            Node::Pow([base, ex]) => {
                merge!(base);
                match ex.as_number() {
                    Some(crate::number::Number::Integer(_)) => {}
                    Some(crate::number::Number::Rational(r)) => {
                        let q = self.number(crate::number::Number::Integer(r.denom().clone()));
                        let root = self.pow_(base, &self.div_(&self.one(), &q));
                        if add(&mut result, root).is_none() {
                            return Ok(None);
                        }
                    }
                    _ => {
                        // `components(f.exp, x) | {f}`
                        let Some(mut s) = self.components_set(ex, x)? else {
                            return Ok(None);
                        };
                        let mut single = ExprSet::new();
                        if add(&mut single, f.clone()).is_none() {
                            return Ok(None);
                        }
                        s = s.copy();
                        s.merge(&single);
                        result.merge(&s);
                    }
                }
            }
            _ => {
                for g in crate::order::sympy_args(f) {
                    merge!(&g);
                }
            }
        }
        Ok(Some(result))
    }
    fn heurisch_terms_set_order(
        &self,
        f: &Expr,
        x: &Expr,
        hints: &Option<Vec<Expr>>,
        dcache: &mut DiffCache,
    ) -> Result<Option<Vec<Expr>>> {
        let Some(mut terms) = self.components_set(f, x)? else {
            return Ok(None);
        };
        match hints {
            Some(h) if h.is_empty() => {
                // `for g in set(terms): ... terms.add(...)`
                let mut list: Vec<Expr> = terms.copy().iter().cloned().collect();
                let before = list.len();
                self.heurisch_hints(&mut list, x, dcache)?;
                for e in list.drain(before..) {
                    if add(&mut terms, e).is_none() {
                        return Ok(None);
                    }
                }
            }
            Some(h) => {
                // `terms |= set(hints)`
                let mut hs = ExprSet::new();
                for g in h {
                    if add(&mut hs, g.clone()).is_none() {
                        return Ok(None);
                    }
                }
                terms.merge(&hs);
            }
            None => {}
        }
        // `for g in set(terms): terms |= components(dcache.get_diff(g), x)`
        let copy: Vec<Expr> = terms.copy().iter().cloned().collect();
        for g in copy {
            let d = self.heurisch_diff(dcache, &g)?;
            let Some(s) = self.components_set(&d, x)? else {
                return Ok(None);
            };
            terms.merge(&s);
        }
        Ok(Some(terms.iter().cloned().collect()))
    }
}

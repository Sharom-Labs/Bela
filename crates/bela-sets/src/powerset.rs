//! `PowerSet(set)` (`sympy/sets/powerset.py`) and `Set.powerset()`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_finiteset_flag, is_set, set_kind};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr};

/// `subsets(seq)`: the combinations of each size, smallest first, each in
/// the order of `seq` (`itertools.combinations`).
fn subsets(seq: &[Expr]) -> Vec<Vec<Expr>> {
    fn combinations(
        seq: &[Expr],
        k: usize,
        start: usize,
        cur: &mut Vec<Expr>,
        out: &mut Vec<Vec<Expr>>,
    ) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..seq.len() {
            if seq.len() - i < k - cur.len() {
                break;
            }
            cur.push(seq[i].clone());
            combinations(seq, k, i + 1, cur, out);
            cur.pop();
        }
    }
    let mut out = vec![];
    for k in 0..=seq.len() {
        combinations(seq, k, 0, &mut vec![], &mut out);
    }
    out
}

/// `PowerSet.__iter__`, fed the elements of the argument one at a time:
/// the empty set first, then for each element `x` the union of
/// `FiniteSet(x)` with each subset found so far.
#[derive(Default)]
pub struct PowerSetIter {
    found: Vec<Expr>,
}

impl PowerSetIter {
    pub fn new() -> PowerSetIter {
        PowerSetIter::default()
    }

    /// The first subset, `EmptySet`.
    pub fn start(&mut self, c: &Context) -> Expr {
        let e = c.empty_set();
        self.found = vec![e.clone()];
        e
    }

    /// The new subsets that contain the next element `x`.
    pub fn push(&mut self, c: &Context, x: &Expr) -> Result<Vec<Expr>> {
        let fx = c.finite_set(vec![x.clone()], true)?;
        let new = self
            .found
            .iter()
            .map(|y| c.set_union(vec![fx.clone(), y.clone()], true))
            .collect::<Result<Vec<_>>>()?;
        self.found.extend(new.iter().cloned());
        Ok(new)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PowersetContext {
    /// `PowerSet(arg)`.
    fn power_set(&self, arg: &Expr) -> Result<Expr>;
    /// `s.powerset()`: `s._eval_powerset()`, else `PowerSet(s)`.
    fn set_powerset(&self, s: &Expr) -> Result<Expr>;
    /// `PowerSet._eval_rewrite_as_FiniteSet`.
    fn sets_power_set_as_finite_set(&self, arg: &Expr) -> Result<Option<Expr>>;
    /// `FiniteSet._eval_rewrite_as_PowerSet(*args)`: the power set whose
    /// elements `args` are.
    fn sets_finite_set_as_power_set(&self, args: &[Expr]) -> Result<Option<Expr>>;
}

impl PowersetContext for crate::Context {
    fn power_set(&self, arg: &Expr) -> Result<Expr> {
        crate::install();
        self.check(arg)?;
        if !is_set(arg) {
            return Err(Error::InvalidArgument(format!("{arg} must be a set.")));
        }
        Ok(self.set_raw(Compound::PowerSet, vec![arg.clone()]))
    }
    fn set_powerset(&self, s: &Expr) -> Result<Expr> {
        crate::install();
        self.check(s)?;
        match set_kind(s) {
            // FiniteSet._eval_powerset
            Some(Compound::FiniteSet) => {
                let sets = subsets(self.elements(s))
                    .into_iter()
                    .map(|sub| self.finite_set(sub, true))
                    .collect::<Result<Vec<_>>>()?;
                self.finite_set(sets, true)
            }
            // EmptySet._eval_powerset
            Some(Compound::EmptySet) => self.finite_set(vec![self.empty_set()], true),
            _ => self.power_set(s),
        }
    }
    fn sets_power_set_as_finite_set(&self, arg: &Expr) -> Result<Option<Expr>> {
        crate::install();
        if is_finiteset_flag(arg) {
            return self.set_powerset(arg).map(Some);
        }
        Ok(None)
    }
    fn sets_finite_set_as_power_set(&self, args: &[Expr]) -> Result<Option<Expr>> {
        crate::install();
        let n = args.len();
        if n == 0 || n & (n - 1) != 0 {
            return Ok(None);
        }
        if !args.iter().all(is_finiteset_flag) {
            return Ok(None);
        }
        let len = |e: &Expr| self.elements(e).len();
        let mut biggest = &args[0];
        for a in &args[1..] {
            if len(a) > len(biggest) {
                biggest = a;
            }
        }
        for sub in subsets(self.elements(biggest)) {
            let sub = self.finite_set(sub, true)?;
            if !args.iter().any(|a| self.set_eq(a, &sub)) {
                return Ok(None);
            }
        }
        self.power_set(biggest).map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PowersetContextInternal {
    /// `PowerSet._contains(other)`: whether the set `other` is a subset of
    /// the argument.
    fn power_set_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `PowerSet._eval_is_subset(other)`.
    fn power_set_is_subset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>>;
}

impl PowersetContextInternal for crate::Context {
    fn power_set_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        if !is_set(other) {
            return Ok(None);
        }
        Ok(self
            .set_is_subset(other, &s.args()[0])?
            .map(|b| self.boolean(b)))
    }
    fn power_set_is_subset(&self, s: &Expr, other: &Expr) -> Result<Option<bool>> {
        crate::install();
        if set_kind(other) == Some(Compound::PowerSet) {
            return self.set_is_subset(&s.args()[0], &other.args()[0]);
        }
        Ok(None)
    }
}

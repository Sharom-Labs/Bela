//! `sympy/calculus/singularities.py`: `singularities` and the
//! monotonicity tests (`is_increasing`, `is_strictly_increasing`,
//! `is_decreasing`, `is_strictly_decreasing`, `is_monotonic`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::error_text::filldedent;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::rewrite::Target;
use crate::set_node::{is_neg_oo, is_oo, is_true};
use crate::traverse::post_order;
use num_rational::BigRational;

/// A monotonicity predicate on the derivative: `>= 0`, `> 0`, `<= 0` or
/// `< 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Monotonic {
    Increasing,
    StrictlyIncreasing,
    Decreasing,
    StrictlyDecreasing,
}

impl Monotonic {
    fn relation(self) -> Compound {
        match self {
            Monotonic::Increasing => Compound::GreaterThan,
            Monotonic::StrictlyIncreasing => Compound::StrictGreaterThan,
            Monotonic::Decreasing => Compound::LessThan,
            Monotonic::StrictlyDecreasing => Compound::StrictLessThan,
        }
    }
}

/// Floor and ceiling are step functions. Comparing one-sided endpoint
/// values proves constancy; ordinary derivative analysis cannot see jumps.
fn rounded_affine_monotonicity(
    c: &crate::Context,
    e: &Expr,
    predicate: Monotonic,
    interval: &Expr,
    variable: &Expr,
) -> Option<bool> {
    let q = |e: &Expr| e.as_number()?.to_big_rational();
    // Rounding evaluation can extract an integer shift (e.g. floor(x + 1)
    // becomes floor(x) + 1). A real constant cannot change monotonicity.
    let rounded = if let Node::Add(terms) = e.node() {
        let mut rest = terms.iter().filter(|term| q(term).is_none());
        let rounded = rest.next()?;
        if rest.next().is_some() {
            return None;
        }
        rounded
    } else {
        e
    };
    let Node::Func(fun @ (Func::Floor | Func::Ceiling), args) = rounded.node() else {
        return None;
    };
    let [argument] = args.as_ref() else {
        return None;
    };
    let coeffs = c.linear_coeffs(argument, std::slice::from_ref(variable))?;
    let [scale, shift] = coeffs.as_slice() else {
        return None;
    };
    let (scale, shift) = (q(scale)?, q(shift)?);
    let zero = BigRational::from_integer(0.into());
    let bounded = match interval.node() {
        Node::Compound(Compound::Reals, _) => None,
        Node::Compound(Compound::Interval, args) => {
            let [lo, hi, lo_open, hi_open] = args.as_ref() else {
                return None;
            };
            let (l, h) = (q(lo), q(hi));
            if (l.is_none() && !is_neg_oo(lo)) || (h.is_none() && !is_oo(hi)) {
                return None;
            }
            match (l, h) {
                (Some(l), Some(h)) if l < h => Some((l, h, is_true(lo_open), is_true(hi_open))),
                (Some(_), Some(_)) => return None,
                _ => None,
            }
        }
        _ => return None,
    };
    // Every interval considered here has positive width and hence contains
    // two points in the same step (even if it crosses several jumps).
    if matches!(
        predicate,
        Monotonic::StrictlyIncreasing | Monotonic::StrictlyDecreasing
    ) {
        return Some(false);
    }
    if scale == zero || (scale > zero) == (predicate == Monotonic::Increasing) {
        return Some(true);
    }
    let Some((mut lo, mut hi, mut lo_open, mut hi_open)) = bounded else {
        return Some(false);
    };
    if scale < zero {
        std::mem::swap(&mut lo, &mut hi);
        std::mem::swap(&mut lo_open, &mut hi_open);
    }
    let (lo, hi) = (&scale * lo + &shift, scale * hi + shift);
    let one = BigRational::from_integer(1.into());
    Some(if *fun == Func::Floor {
        let last = if hi_open && hi.is_integer() {
            hi - &one
        } else {
            hi.floor()
        };
        lo.floor() == last
    } else {
        let first = if lo_open && lo.is_integer() {
            lo + &one
        } else {
            lo.ceil()
        };
        first == hi.ceil()
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CalculusSingularitiesContext {
    /// `solveset(f, x, domain)`.
    fn solveset_real_domain(&self, f: &Expr, x: &Expr, domain: &Expr) -> Result<Expr>;
    /// `singularities(expression, symbol, domain)`.
    fn singularities(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `monotonicity_helper(expression, predicate, interval, variable)`:
    /// reject interior singularities before testing whether `interval` is a
    /// subset of where the derivative satisfies the predicate.
    fn monotonicity(
        &self,
        e: &Expr,
        predicate: Monotonic,
        interval: &Expr,
        variable: &Expr,
    ) -> Result<Option<bool>>;
    /// `is_monotonic(expression, interval, variable)`: reject interior
    /// singularities, then check that the derivative has no zeros in `interval`.
    fn is_monotonic(&self, e: &Expr, interval: &Expr, variable: &Expr) -> Result<bool>;
}

impl CalculusSingularitiesContext for crate::Context {
    fn solveset_real_domain(&self, f: &Expr, x: &Expr, domain: &Expr) -> Result<Expr> {
        crate::ext::solve::solveset(self, f, x, domain)
    }
    fn singularities(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let msg = || {
            Error::NotImplemented(filldedent(
                "Methods for determining the singularities of this function have not been developed.",
            ))
        };
        let solve = |e: &Expr| match crate::ext::solve::solveset(self, e, symbol, domain) {
            Err(Error::NotImplemented(_)) => Err(msg()),
            r => r,
        };
        let e = self.rewrite_funcs(
            f,
            &[Func::Sec, Func::Csc, Func::Cot, Func::Tan],
            Target::Cos,
        )?;
        let e = self.rewrite_funcs(
            &e,
            &[Func::Sech, Func::Csch, Func::Coth, Func::Tanh],
            Target::Cosh,
        )?;
        let mut sings = self.empty_set();
        let mut seen: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(&e)) {
            if seen.contains(&n) {
                continue;
            }
            seen.push(n.clone());
            if let Node::Pow([b, ex]) = n.node()
                && !matches!(b.node(), Node::Special(Special::E))
            {
                if facts(ex).infinite() == Some(true) {
                    return Err(msg());
                }
                if b.is_zero() || matches!(b.node(), Node::Special(Special::ComplexInfinity)) {
                    // Preserve the exact solution set, including clipped and
                    // disconnected components. This is a nonfinite obstruction,
                    // not a certificate of continuity at zero exponent. Negative
                    // coefficients canonically turn 0**(-h) into zoo**h.
                    let op = if b.is_zero() {
                        Compound::StrictLessThan
                    } else {
                        Compound::StrictGreaterThan
                    };
                    let operand = self.zero_power_order_operand(ex, symbol)?;
                    let obstruction = self.relational(op, &operand, &self.zero())?;
                    sings = self.union2(&sings, &solve(&obstruction)?)?;
                    continue;
                }
                if facts(ex).negative() == Some(true) {
                    sings = self.union2(&sings, &solve(b)?)?;
                } else if self.free_symbols(ex).contains(symbol) {
                    let roots = solve(b)?;
                    // A nowhere-zero base has no such obstruction; do not ask
                    // an unrelated complex exponent to satisfy a real ordering.
                    if self.set_is_empty(&roots)? == Some(true) {
                        continue;
                    }
                    let negative = self.relational(Compound::StrictLessThan, ex, &self.zero())?;
                    let negative = solve(&negative)?;
                    sings = self.union2(&sings, &self.intersect2(&roots, &negative)?)?;
                }
            }
        }
        let mut seen: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(f)) {
            if seen.contains(&n) {
                continue;
            }
            seen.push(n.clone());
            if let Node::Func(Func::Log | Func::Asech | Func::Acsch, a) = n.node() {
                sings = self.union2(&sings, &solve(&a[0])?)?;
            }
        }
        let mut seen: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(f)) {
            if seen.contains(&n) {
                continue;
            }
            seen.push(n.clone());
            if let Node::Func(Func::Atanh | Func::Acoth, a) = n.node() {
                let one = self.one();
                sings = self.union2(&sings, &solve(&self.sub(&a[0], &one)?)?)?;
                sings = self.union2(&sings, &solve(&self.add([a[0].clone(), one])?)?)?;
            }
        }
        Ok(sings)
    }
    fn monotonicity(
        &self,
        e: &Expr,
        predicate: Monotonic,
        interval: &Expr,
        variable: &Expr,
    ) -> Result<Option<bool>> {
        if let Some(verified) = rounded_affine_monotonicity(self, e, predicate, interval, variable)
        {
            return Ok(Some(verified));
        }
        if self.has_interior_singularities(e, interval, variable)? {
            return Ok(Some(false));
        }
        let d = self.diff1(e, variable)?;
        let rel = self.relational(predicate.relation(), &d, &self.zero())?;
        let pred = self.solveset_real_domain(&rel, variable, &self.reals())?;
        self.set_is_subset(interval, &pred)
    }
    fn is_monotonic(&self, e: &Expr, interval: &Expr, variable: &Expr) -> Result<bool> {
        if rounded_affine_monotonicity(self, e, Monotonic::Increasing, interval, variable).is_some()
        {
            // Rounding preserves order; a negative affine slope reverses it.
            return Ok(true);
        }
        if self.has_interior_singularities(e, interval, variable)? {
            return Ok(false);
        }
        let d = self.diff1(e, variable)?;
        let turning = self.solveset_real_domain(&d, variable, interval)?;
        let i = self.intersect2(interval, &turning)?;
        Ok(crate::set_node::set_kind(&i) == Some(Compound::EmptySet))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CalculusSingularitiesContextInternal {
    /// `e.rewrite([funcs], target)`: only those classes rewritten,
    /// innermost first.
    fn rewrite_funcs(&self, e: &Expr, funcs: &[Func], target: Target) -> Result<Expr>;
    /// Whether a real interval contains an interior singularity. A local
    /// derivative sign cannot establish global monotonicity across a pole.
    /// Excluded endpoints do not obstruct monotonicity on the interval.
    fn has_interior_singularities(
        &self,
        e: &Expr,
        interval: &Expr,
        variable: &Expr,
    ) -> Result<bool>;
}

impl CalculusSingularitiesContextInternal for crate::Context {
    fn rewrite_funcs(&self, e: &Expr, funcs: &[Func], target: Target) -> Result<Expr> {
        if !post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(g, _) if funcs.contains(g)))
        {
            return Ok(e.clone());
        }
        self.replace_bottom_up(e, &mut |n| {
            if let Node::Func(g, _) = n.node()
                && funcs.contains(g)
            {
                let args = crate::order::sympy_args(n);
                return self.rewrite_node(n, &args, target);
            }
            Ok(None)
        })
    }
    fn has_interior_singularities(
        &self,
        e: &Expr,
        interval: &Expr,
        variable: &Expr,
    ) -> Result<bool> {
        let sings = match self.singularities(e, variable, interval) {
            Ok(sings) => sings,
            // Match SymPy #28590/#28990: only an unimplemented singularity
            // analysis leaves the existing derivative test in charge. Do not
            // swallow failures in set operations or other engine errors.
            Err(Error::NotImplemented(_)) => return Ok(false),
            Err(err) => return Err(err),
        };
        if self.set_is_subset(interval, &self.reals())? != Some(true) {
            return Ok(false);
        }
        let interior = self.set_interior(interval)?;
        let interior_sings = self.intersect2(&interior, &sings)?;
        Ok(crate::set_node::set_kind(&interior_sings) != Some(Compound::EmptySet))
    }
}

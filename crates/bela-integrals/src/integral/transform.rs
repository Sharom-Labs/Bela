//! `Integral.transform(x, u)`: a change of the integration variable,
//! `x = f(u)` (or `F(x) = u`), with the limits mapped through it.
//!
//! The equation `F(x) = f(u)` is solved for the polynomial (after
//! clearing denominators) case only, which is where SymPy's `solve` gives
//! a closed form for the transformations used in practice.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;

fn value_err(m: &str) -> Error {
    Error::InvalidArgument(m.into())
}

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralTransformContext {
    /// `Integral.transform(x, u)`; `u` is `f(u)` or the pair
    /// `(f(u), u)` (`uvar` given).
    fn integral_transform(&self, e: &Expr, x: &Expr, u: &Expr, uvar: Option<&Expr>)
    -> Result<Expr>;
}

impl IntegralTransformContext for crate::Context {
    fn integral_transform(
        &self,
        e: &Expr,
        x: &Expr,
        u: &Expr,
        uvar: Option<&Expr>,
    ) -> Result<Expr> {
        self.check(e)?;
        let args = e.args();
        let limits = &args[1..];
        let variables: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
        let d = self.dummy(Some("d"), &[], None)?;
        let xfree: Vec<Expr> = self
            .free_symbols(x)
            .into_iter()
            .filter(|s| variables.contains(s))
            .collect();
        if xfree.len() > 1 {
            return Err(value_err(&format!(
                "F(x) can only contain one of: {}",
                crate::display::to_str(&self.tuple_(variables.clone()))
            )));
        }
        let xvar = xfree.into_iter().next().unwrap_or_else(|| d.clone());
        if !variables.contains(&xvar) {
            return Ok(e.clone());
        }
        let uvar = match uvar {
            None => {
                let ufree: Vec<Expr> = self.free_symbols(u).into_iter().collect();
                if ufree.is_empty() {
                    return Err(value_err("f(u) cannot be a constant"));
                }
                if ufree.len() > 1 {
                    return Err(value_err(
                        "When f(u) has more than one free symbol, the one replacing x must be identified: pass f(u) as (f(u), u)",
                    ));
                }
                ufree[0].clone()
            }
            Some(v) => {
                if !self.free_symbols(u).contains(v) {
                    return Err(value_err(
                        "Expecting a tuple (expr, symbol) where symbol identified a free symbol in expr, but symbol is not in expr's free symbols.",
                    ));
                }
                if !is_symbol(v) {
                    return Err(value_err(&format!(
                        "Expecting a tuple (expr, symbol) but didn't get a symbol; got {v}"
                    )));
                }
                v.clone()
            }
        };
        if is_symbol(x) && is_symbol(u) {
            let m: ExprMap<Expr> = [(x.clone(), u.clone())].into_iter().collect();
            return Ok(self.xreplace_one(e, &m));
        }
        if !is_symbol(x) && !is_symbol(u) {
            return Err(value_err("either x or u must be a symbol"));
        }
        if uvar == xvar {
            let ud = self.subs_(u, &uvar, &d)?;
            let r = self.integral_transform(e, x, &ud, Some(&d))?;
            let m: ExprMap<Expr> = [(d.clone(), uvar.clone())].into_iter().collect();
            return Ok(self.xreplace_one(&r, &m));
        }
        let (f, big_f) = if !is_symbol(x) {
            let big_f = vec![self.subs_(x, &xvar, &d)?];
            let soln = self.solve_poly_for(&self.sub_(u, x), &xvar)?;
            if soln.is_empty() {
                return Err(value_err("no solution for solve(F(x) - f(u), x)"));
            }
            let f = soln
                .iter()
                .map(|fi| self.subs_(fi, &uvar, &d))
                .collect::<Result<Vec<_>>>()?;
            (f, big_f)
        } else if matches!(u.node(), Node::Pow([base, exponent])
            if *base == uvar && *exponent == self.half())
            && matches!(limits, [limit] if limit.args().len() == 3
            && limit.args()[1..].iter().all(|a| {
                facts(a).nonnegative() == Some(true) && facts(a).finite() == Some(true)
            }))
            && matches!(uvar.node(), Node::Symbol(s) if s.given().is_empty())
            && !self.free_symbols(e).contains(&uvar)
        {
            // The principal square root is a bijection between the squared
            // interval and the original nonnegative interval. Squaring the
            // equation without that domain proof would admit a false branch.
            (
                vec![self.subs_(u, &uvar, &d)?],
                vec![self.pow_(&d, &self.int(2))],
            )
        } else {
            let f = vec![self.subs_(u, &uvar, &d)?];
            let (pdiff, reps) = self.posify_syms(&self.sub_(u, x))?;
            let puvar = reps.get(&uvar).cloned().unwrap_or_else(|| uvar.clone());
            let back: ExprMap<Expr> = reps.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
            let mut soln = self.solve_poly_for(&pdiff, &puvar)?;
            let mut back = back;
            if soln.is_empty() {
                // `x = -u` has no solution for a positive `x` and `u`.
                back = ExprMap::default();
                soln = self.solve_poly_for(&self.sub_(u, x), &uvar)?;
            }
            if soln.is_empty() {
                return Err(value_err("no solution for solve(F(x) - f(u), u)"));
            }
            let big_f = soln
                .iter()
                .map(|s| self.subs_(&self.xreplace_one(s, &back), &xvar, &d))
                .collect::<Result<Vec<_>>>()?;
            (f, big_f)
        };
        let mut newfuncs: Vec<Expr> = vec![];
        for fi in &f {
            let g = self.mul_(vec![self.subs_(&args[0], &xvar, fi)?, self.diff1(fi, &d)?]);
            let g = self.subs_(&g, &d, &uvar)?;
            if !newfuncs.contains(&g) {
                newfuncs.push(g);
            }
        }
        if newfuncs.len() > 1 {
            return Err(value_err(
                "The mapping between F(x) and f(u) did not give a unique integrand.",
            ));
        }
        let mut newfunc = newfuncs.pop().expect("a solution");
        let calc_limit_1 = |fi: &Expr, a: &Expr, b: &Expr| -> Result<Expr> {
            let wok = self.subs_(fi, &d, a)?;
            if matches!(wok.node(), Node::Special(Special::NaN))
                || (facts(&wok).finite() == Some(false) && facts(a).finite() == Some(true))
            {
                let s = self.mul_(vec![self.func_(Func::Sign, vec![b.clone()]), fi.clone()]);
                return self.limit(&s, &d, a, "+");
            }
            Ok(wok)
        };
        let calc_limit = |a: &Expr, b: &Expr| -> Result<Expr> {
            let mut vals: Vec<Expr> = vec![];
            for fi in &big_f {
                let v = calc_limit_1(fi, a, b)?;
                if !vals.contains(&v) {
                    vals.push(v);
                }
            }
            if vals.len() > 1 {
                return Err(value_err(
                    "The mapping between F(x) and f(u) did not give a unique limit.",
                ));
            }
            Ok(vals.remove(0))
        };
        let mut newlimits = vec![];
        for xab in limits {
            let l = xab.args();
            if l[0] != xvar {
                newlimits.push(xab.clone());
                continue;
            }
            match l.len() {
                3 => {
                    for new in &big_f {
                        if self.breaks_between(new, &d, &l[1], &l[2])? {
                            return Err(value_err(
                                "The mapping between F(x) and f(u) has a pole between the limits.",
                            ));
                        }
                    }
                    let (mut a, mut b) = (calc_limit(&l[1], &l[2])?, calc_limit(&l[2], &l[1])?);
                    let gt = self.relational(
                        Compound::StrictGreaterThan,
                        &self.sub_(&a, &b),
                        &self.zero(),
                    )?;
                    if matches!(gt.node(), Node::Special(Special::True)) {
                        std::mem::swap(&mut a, &mut b);
                        newfunc = self.neg_(&newfunc);
                    }
                    newlimits.push(self.tuple_(vec![uvar.clone(), a, b]));
                }
                2 => {
                    let a = calc_limit(&l[1], &self.one())?;
                    newlimits.push(self.tuple_(vec![uvar.clone(), a]));
                }
                _ => newlimits.push(self.tuple_(vec![uvar.clone()])),
            }
        }
        self.integral_(&newfunc, newlimits)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntegralTransformContextInternal {
    /// The solutions of `eq = 0` for `v` when `eq` is a rational function
    /// whose numerator is a polynomial in `v` (`solve(eq, v)`), those
    /// known to contradict `v`'s assumptions dropped.
    fn solve_poly_for(&self, eq: &Expr, v: &Expr) -> Result<Vec<Expr>>;
    /// Whether the new variable `new(d)` is known to be infinite for a `d`
    /// strictly between `a` and `b`: `1/x` for `x` from -1 to 1 takes all values
    /// but those between -1 and 1.
    fn breaks_between(&self, new: &Expr, d: &Expr, a: &Expr, b: &Expr) -> Result<bool>;
    /// `posify(e)`: the symbols not known positive replaced by positive
    /// Dummies, and the map back.
    fn posify_syms(&self, e: &Expr) -> Result<(Expr, ExprMap<Expr>)>;
}

impl IntegralTransformContextInternal for crate::Context {
    fn solve_poly_for(&self, eq: &Expr, v: &Expr) -> Result<Vec<Expr>> {
        let (num, _) = self.as_numer_denom(&self.together_(eq));
        let p = self
            .as_poly_opt(&num, std::slice::from_ref(v))?
            .ok_or_else(|| Error::NotImplemented(format!("solving {eq} = 0 for {v}")))?;
        if self.poly_degree(&p, 0).unwrap_or(0) < 1 {
            return Ok(vec![]);
        }
        let roots = self.roots_dict(&p, false)?;
        if roots.iter().map(|(_, m)| m).sum::<usize>()
            < self.poly_degree(&p, 0).unwrap_or(0) as usize
        {
            return Err(Error::NotImplemented(format!("solving {eq} = 0 for {v}")));
        }
        let pos = facts(v).positive() == Some(true);
        Ok(roots
            .into_iter()
            .map(|(r, _)| r)
            .filter(|r| !(pos && facts(r).positive() == Some(false)))
            .collect())
    }
    fn breaks_between(&self, new: &Expr, d: &Expr, a: &Expr, b: &Expr) -> Result<bool> {
        use crate::interval::IntervalContextInternal as _;
        let (_, denominator) = self.as_numer_denom(&self.together_(new));
        if !self.has_free(&denominator, d) {
            return Ok(false);
        }
        let (low, high) = if self.is_lt(b, a) == Some(true) {
            (b, a)
        } else {
            (a, b)
        };
        let Some(points) = self.interval_singularities(new, d, a, b)? else {
            return Ok(false);
        };
        Ok(points.iter().any(|s| {
            self.is_lt(low, s) == Some(true)
                && self.is_lt(s, high) == Some(true)
                && self
                    .subs_(new, d, s)
                    .is_ok_and(|v| crate::interval::has_illegal(&v))
        }))
    }
    fn posify_syms(&self, e: &Expr) -> Result<(Expr, ExprMap<Expr>)> {
        let mut reps = ExprMap::default();
        for s in self.free_symbols(e) {
            if facts(&s).positive().is_none() {
                let name = match s.node() {
                    Node::Symbol(sym) => sym.name().to_string(),
                    _ => continue,
                };
                reps.insert(s, self.dummy(Some(&name), &[(Fact::Positive, true)], None)?);
            }
        }
        Ok((self.xreplace_one(e, &reps), reps))
    }
}

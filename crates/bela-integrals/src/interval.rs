//! `_eval_interval(x, a, b)`: an antiderivative evaluated between limits,
//! `F(b) - F(a)`, through `limit` at the endpoints where substitution gives
//! an infinity or NaN, and across the poles and logarithmic singularities
//! inside the interval (`Expr._eval_interval`). A `Piecewise` and an
//! `ExprWithLimits` have their own.
//!
//! Ported from SymPy 1.14 (`sympy/core/expr.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use bela_series::asymptotic::branch_cuts;

use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::integral::pole_free::PoleFree;
use crate::traverse::{has, post_order};

fn not_impl(m: &str) -> Error {
    Error::NotImplemented(m.into())
}

/// Finitely many points that include every member of the set `s`, if its
/// form shows them: `{p} ∩ Reals`, `{p} \ A` and `{p | condition}` all lie in
/// `{p}`. A superset is enough for singularities: a point that turns out to
/// be regular adds no jump.
fn finite_superset(c: &crate::Context, s: &Expr) -> Option<Vec<Expr>> {
    match crate::set_node::set_kind(s)? {
        Compound::EmptySet => Some(vec![]),
        Compound::FiniteSet => Some(c.elements(s).to_vec()),
        Compound::Intersection => s.args().iter().find_map(|a| finite_superset(c, a)),
        Compound::Complement => finite_superset(c, &s.args()[0]),
        Compound::ConditionSet => finite_superset(c, &s.args()[2]),
        Compound::Union => {
            let mut all = vec![];
            for a in s.args() {
                all.extend(finite_superset(c, a)?);
            }
            Some(all)
        }
        _ => None,
    }
}

/// Whether `e` has `nan`, `oo`, `-oo`, `zoo` or an `AccumulationBounds`.
fn has_illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(
            n.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            ) | Node::Compound(Compound::AccumBounds, _)
        )
    })
}

fn may_be_zero(b: &bela_ball_eval::Ball) -> bool {
    use bela_ball_eval::Sign;
    !matches!(
        bela_ball_eval::ball_sign(b),
        Ok(Sign::Positive | Sign::Negative)
    )
}

/// Whether the constant `s` is proved to have an imaginary part, so that it
/// isn't a point of the interval.
fn off_axis(s: &Expr) -> bool {
    crate::assume::is_number(s)
        && crate::assume::facts(s).extended_real() != Some(true)
        && bela_ball_eval::evaluate_complex_at(s, &[], 128)
            .is_ok_and(|value| !may_be_zero(&value.im))
}

/// `v`, unless it has a logarithm or negative power of a constant that can't
/// be told apart from zero, as in `log(2 - tan(atan(2)))` written with
/// complex logarithms: the value may be infinite.
fn separated(v: Expr) -> Result<Expr> {
    for n in post_order(std::slice::from_ref(&v)) {
        let u = match n.node() {
            Node::Func(Func::Log, a) => &a[0],
            Node::Pow([b, p]) if crate::assume::facts(p).negative() == Some(true) => b,
            _ => continue,
        };
        if u.args().is_empty()
            || crate::assume::facts(u).zero() == Some(false)
            || post_order(std::slice::from_ref(u))
                .iter()
                .any(|s| matches!(s.node(), Node::Symbol(_)))
        {
            continue;
        }
        if let Ok(value) = bela_ball_eval::evaluate_complex_at(u, &[], 256)
            && may_be_zero(&value.re)
            && may_be_zero(&value.im)
        {
            return Err(not_impl("a singularity too close to tell"));
        }
    }
    Ok(v)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntervalContext {
    /// `e._eval_interval(x, a, b)`, for the bindings.
    fn eval_interval_of(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
}

impl IntervalContext for crate::Context {
    fn eval_interval_of(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        self.check_all([e, x])?;
        self.check_all(a.into_iter().chain(b))?;
        self.eval_interval(e, x, a, b)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntervalContextInternal {
    /// `e._eval_interval(x, a, b)` for any expression: a `Piecewise`, an
    /// `ExprWithLimits`, or `Expr._eval_interval`.
    fn eval_interval(&self, e: &Expr, x: &Expr, a: Option<&Expr>, b: Option<&Expr>)
    -> Result<Expr>;
    /// `Expr._eval_interval(x, a, b)`; NotImplemented when a singularity
    /// may or may not lie inside the interval.
    fn expr_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
    /// `expr_eval_interval` with the condition under which the value holds:
    /// `Some(c)` when finite parameter-dependent singularities could not be
    /// placed against the limits (the value is right when each lies
    /// strictly outside `[min(a, b), max(a, b)]`). The conditions `placed`
    /// keep the poles of the integrand out, and are part of it.
    fn expr_eval_interval_cond(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
        placed: &[PoleFree],
    ) -> Result<(Expr, Option<Expr>)>;
    /// `e` at the end `at` of the interval, or its limit from inside (from
    /// the right when `plus`) where the value is infinite or undefined.
    fn end_value(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr>;
    /// The limit of `e` at `at` from the right (`plus`) or left.
    fn one_sided(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr>;
    /// The antiderivative `e` of `f` between `a` and `b`, followed across
    /// the branch cuts of its functions (see `integral::path`); `None` when
    /// it has none to cross, or they can't be followed.
    fn eval_followed(
        &self,
        f: &Expr,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>>;
    /// The zeros in `[min(a, b), max(a, b)]` of the `singular_conditions`
    /// of `e`, in the order of their `FiniteSet`; `None` when
    /// they cannot be determined (`solveset` fails or doesn't give a finite
    /// set): unknown, never "no singularities".
    fn interval_singularities(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Vec<Expr>>>;
    /// Expressions whose real zeros include every point where `e` can be
    /// infinite or jump: the denominator of `e.cancel()` and of the
    /// arguments of its functions, the arguments of its logarithms, the
    /// poles of its tangents, and the singular points of `Ei`, `li`, ...
    fn singular_conditions(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// The zeros of the `singular_conditions` that can be found.
    fn known_singularities(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
}

impl IntervalContextInternal for crate::Context {
    fn eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        match e.node() {
            Node::Func(Func::Piecewise, _) => self.piecewise_eval_interval(e, x, a, b),
            Node::Compound(k, _) if k.has_limits() => self.limits_eval_interval(e, x, a, b),
            _ => self.expr_eval_interval(e, x, a, b),
        }
    }
    fn expr_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        match self.expr_eval_interval_cond(e, x, a, b, &[])? {
            (value, None) => Ok(value),
            (_, Some(_)) => Err(not_impl("could not place a singularity against the limits")),
        }
    }
    fn end_value(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr> {
        let v = self.subs_(e, x, at)?;
        if !has_illegal(&v) && !branch_cuts::reaches_cut(self, e, x, at)? {
            return separated(v);
        }
        self.one_sided(e, x, at, plus)
    }
    fn one_sided(&self, e: &Expr, x: &Expr, at: &Expr, plus: bool) -> Result<Expr> {
        let v = self.limit(e, x, at, if plus { "+" } else { "-" })?;
        if super::has_node(e, |n| matches!(n.node(), Node::Special(Special::NaN))) {
            return Ok(v);
        }
        // `oo - oo*I`: the terms were bounded one by one.
        let mixed = matches!(v.node(), Node::Add(terms)
            if terms.iter().filter(|t| has_illegal(t)).count() > 1);
        if mixed
            || matches!(
                v.node(),
                Node::Compound(Compound::Limit, _) | Node::Special(Special::NaN)
            )
        {
            return Err(not_impl("Could not compute limit"));
        }
        separated(v)
    }
    fn eval_followed(
        &self,
        f: &Expr,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>> {
        use super::integral::path::{Continuation, continue_along};
        let Continuation::Pieces(pieces) = continue_along(self, f, e, x, a, b)? else {
            return Ok(None);
        };
        let Some(points) = self.interval_singularities(e, x, a, b)? else {
            return Ok(None);
        };
        let mut terms = vec![];
        for (left, right, p, q) in pieces {
            let forward = self.is_lt(&p, &q) == Some(true);
            for s in &points {
                let (lo, hi) = if forward { (&p, &q) } else { (&q, &p) };
                match (self.is_lt(lo, s), self.is_lt(s, hi)) {
                    (Some(false), _) | (_, Some(false)) => continue,
                    (Some(true), Some(true)) => {}
                    _ => return Ok(None),
                }
                // Only a pole: the followed function is another one on its
                // other side, so a finite jump can't be read off.
                let above = self.one_sided(e, x, s, true)?;
                let below = self.one_sided(e, x, s, false)?;
                if above != below || has_illegal(&above) {
                    if !has_illegal(&above) && !has_illegal(&below) {
                        return Ok(None);
                    }
                    let (first, second) = if forward {
                        (below, above)
                    } else {
                        (above, below)
                    };
                    terms.extend([first, self.neg_(&second)]);
                }
            }
            terms.push(self.end_value(&right, x, &q, !forward)?);
            terms.push(self.neg_(&self.end_value(&left, x, &p, forward)?));
        }
        Ok(Some(self.add_(terms)))
    }
    fn expr_eval_interval_cond(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
        placed: &[PoleFree],
    ) -> Result<(Expr, Option<Expr>)> {
        if a.is_none() && b.is_none() {
            return Err(Error::InvalidArgument(
                "Both interval ends cannot be None.".into(),
            ));
        }
        // `(a < b) != False`, with a missing end counting as not False.
        let forward = match (a, b) {
            (Some(a), Some(b)) => self.is_lt(a, b) != Some(false),
            _ => true,
        };
        let endpoint = |c: Option<&Expr>, left: bool| -> Result<Expr> {
            match c {
                Some(c) => self.end_value(e, x, c, forward == left),
                None => Ok(self.zero()),
            }
        };
        if let (Some(a), Some(b)) = (a, b)
            && a == b
        {
            return Ok((self.zero(), None));
        }
        let va = endpoint(a, true)?;
        if matches!(va.node(), Node::Special(Special::NaN)) {
            return Ok((va, None));
        }
        let vb = endpoint(b, false)?;
        // `(a and b) is None`
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            _ => return Ok((self.sub_(&vb, &va), None)),
        };
        let mut value = self.sub_(&vb, &va);
        // Conditions `s < lo or s > hi` for the undecided points.
        let mut outside = vec![];
        if is_comparable(a) && is_comparable(b) {
            // A singularity search that cannot decide (an unsolved
            // equation, a non-finite solution set, a point whose position
            // against the limits is unknown) must never be read as "no
            // jumps": F(b) - F(a) would be returned across a hidden one.
            let Some(points) = self.interval_singularities(e, x, a, b)? else {
                return Err(not_impl(
                    "could not locate the singularities of the antiderivative",
                ));
            };
            for s in points {
                if matches!(value.node(), Node::Special(Special::NaN)) {
                    break;
                }
                // `Some(true)`: strictly between; `Some(false)`: outside or
                // at an end; `None`: undecided.
                let inside = |lo: &Expr, hi: &Expr| -> Option<bool> {
                    match (self.is_lt(lo, &s), self.is_lt(&s, hi)) {
                        (Some(true), Some(true)) => Some(true),
                        (Some(false), _) | (_, Some(false)) => Some(false),
                        _ => None,
                    }
                };
                let (Some(fwd), Some(bwd)) = (inside(a, b), inside(b, a)) else {
                    // A finite point depending on parameters: the value
                    // holds only while it stays out of the interval. For a
                    // pole of the integrand that is known already.
                    if placed
                        .iter()
                        .any(|pole| self.expand_(&self.xreplace1(&pole.factor, x, &s)).is_zero())
                    {
                        continue;
                    }
                    let (lo, hi) = if self.is_lt(b, a) == Some(true) {
                        (b, a)
                    } else {
                        (a, b)
                    };
                    // Real and imaginary parts keep every comparison real
                    // (`solveset` over the reals may give a point that is
                    // real only for some parameter values).
                    let (re, im) = (self.re_(&s), self.im_(&s));
                    let off_axis = self.relational(Compound::Unequality, &im, &self.zero())?;
                    let below = self.relational(Compound::StrictLessThan, &re, lo)?;
                    let above = self.relational(Compound::StrictLessThan, hi, &re)?;
                    outside.push(self.and_or(false, vec![off_axis, below, above])?);
                    continue;
                };
                if fwd {
                    let r = self.one_sided(e, x, &s, true)?;
                    let l = self.one_sided(e, x, &s, false)?;
                    value = self.add_(vec![value, self.neg_(&r), l]);
                } else if bwd {
                    let r = self.one_sided(e, x, &s, true)?;
                    let l = self.one_sided(e, x, &s, false)?;
                    value = self.add_(vec![value, r, self.neg_(&l)]);
                }
            }
        } else if !matches!(value.node(), Node::Special(Special::NaN)) {
            // Symbolic limits: the result is the generic one, for limits
            // with no singularity between them, unless one is known to be
            // there.
            for s in self.known_singularities(e, x)? {
                let between = |lo: &Expr, hi: &Expr| {
                    self.is_lt(lo, &s) == Some(true) && self.is_lt(&s, hi) == Some(true)
                };
                let (fwd, bwd) = (between(a, b), between(b, a));
                if !fwd && !bwd {
                    continue;
                }
                let above = self.one_sided(e, x, &s, true)?;
                let below = self.one_sided(e, x, &s, false)?;
                let (first, second) = if fwd { (below, above) } else { (above, below) };
                value = self.add_(vec![value, first, self.neg_(&second)]);
            }
        }
        let conditions = placed.iter().map(|pole| pole.condition.clone());
        outside.extend(conditions.filter(|e| !matches!(e.node(), Node::Special(Special::True))));
        let cond = if outside.is_empty() {
            None
        } else {
            // The value doesn't hold for parameters at which it, or a point
            // that was compared, is not defined.
            let known = self.and_or(true, outside.clone())?;
            // What is left to say about `base != 0` beside the conditions: the
            // zeros that they don't exclude, or `None` for `base != 0` itself.
            let left_out = |base: &Expr| -> Option<Vec<(Expr, Expr)>> {
                let symbols = self.free_symbols(base);
                symbols.iter().find_map(|a| {
                    let zeros = crate::ext::solve::solveset_complex(self, base, a).ok()?;
                    let mut zeros = finite_superset(self, &zeros)?;
                    let count = zeros.len();
                    zeros.retain(|zero| {
                        !self
                            .subs_(&known, a, zero)
                            .is_ok_and(|e| matches!(e.node(), Node::Special(Special::False)))
                    });
                    // With another parameter the zeros may not be all of them.
                    (zeros.is_empty() && count > 0 || zeros.len() < count && symbols.len() == 1)
                        .then(|| zeros.into_iter().map(|zero| (a.clone(), zero)).collect())
                })
            };
            let mut defined = vec![];
            for n in post_order(&[&[value.clone()], &outside[..]].concat()) {
                if let Node::Pow([base, power]) = n.node()
                    && crate::assume::facts(power).negative() == Some(true)
                    && !has(base, x)
                    && !self.free_symbols(base).is_empty()
                {
                    for (side, zero) in
                        left_out(base).unwrap_or_else(|| vec![(base.clone(), self.zero())])
                    {
                        let nonzero = self.relational(Compound::Unequality, &side, &zero)?;
                        if !defined.contains(&nonzero) {
                            defined.push(nonzero);
                        }
                    }
                }
                // A root goes to infinity where the leading coefficient of
                // the polynomial of a `RootSum` vanishes.
                if let Node::Compound(Compound::RootSum, args) = n.node()
                    && let Some(p) = self.as_poly_opt(&args[0], std::slice::from_ref(&args[2]))?
                    && let leading = self.poly_lc(&p)
                    && let symbols = self.free_symbols(&leading).into_iter().collect::<Vec<_>>()
                    && !symbols.is_empty()
                {
                    let zeros = left_out(&leading).unwrap_or_else(|| {
                        let one = match &symbols[..] {
                            [a] => crate::ext::solve::solveset_complex(self, &leading, a)
                                .ok()
                                .and_then(|s| finite_superset(self, &s)),
                            _ => None,
                        };
                        match one {
                            Some(zeros) => zeros
                                .into_iter()
                                .map(|zero| (symbols[0].clone(), zero))
                                .collect(),
                            None => vec![(leading.clone(), self.zero())],
                        }
                    });
                    for (side, value) in zeros {
                        let other = self.relational(Compound::Unequality, &side, &value)?;
                        if !defined.contains(&other) {
                            defined.push(other);
                        }
                    }
                }
            }
            outside.splice(0..0, defined);
            Some(self.and_or(true, outside)?)
        };
        Ok((value, cond))
    }
    fn singular_conditions(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut zeros = vec![self.as_numer_denom(&self.cancel(e, &[])?).1];
        // Logs and tangents under a `Lambda` (a `RootSum` antiderivative)
        // depend on its bound variable: not real points of the interval.
        let free = self.free_symbols(e);
        let bound = |u: &Expr| self.free_symbols(u).iter().any(|s| !free.contains(s));
        let one = self.one();
        let real = self.dummy(None, &[(crate::assume::Fact::Real, true)], None)?;
        let func = |f: Func, u: &Expr| self.func_(f, vec![u.clone()]);
        for n in post_order(std::slice::from_ref(e)) {
            let arguments = match n.node() {
                Node::Func(_, args) => args.as_ref(),
                Node::Pow(args) => &args[..],
                _ => continue,
            };
            let Some(u) = arguments.last() else { continue };
            if !has(&n, x) || bound(&n) {
                continue;
            }
            match n.node() {
                Node::Func(Func::Log, _) => zeros.push(u.clone()),
                // The poles of tan/sec (cos u = 0) and cot/csc (sin u = 0):
                // a tan(x/2) (Weierstrass) antiderivative jumps there.
                Node::Func(Func::Tan | Func::Sec, _) => zeros.push(func(Func::Cos, u)),
                Node::Func(Func::Cot | Func::Csc, _) => zeros.push(func(Func::Sin, u)),
                // `acot` and `sign` jump at zero; the others are infinite
                // there. The jump of a `Heaviside` belongs to the integral:
                // it comes from a `DiracDelta`.
                Node::Func(
                    Func::Acot
                    | Func::Sign
                    | Func::Ei
                    | Func::Ci
                    | Func::Chi
                    | Func::Expint
                    | Func::Uppergamma
                    | Func::Bessely
                    | Func::Besselk,
                    _,
                ) => zeros.push(u.clone()),
                Node::Func(Func::LogIntegral, _) => zeros.push(self.sub_(u, &one)),
                Node::Func(Func::Atanh | Func::Acoth, _) => {
                    zeros.push(self.sub_(u, &one));
                    zeros.push(self.add2_(u, &one));
                }
                _ => {}
            }
            // `atan(u)` and `acot(u)` are infinite at `u = +-I`, which
            // `sqrt(x)` reaches for a negative `x`.
            if matches!(n.node(), Node::Func(Func::Atan | Func::Acot, _))
                && crate::assume::facts(&self.xreplace1(u, x, &real)).extended_real() != Some(true)
            {
                let square = self.expand_(&self.mul_(vec![u.clone(), u.clone()]));
                zeros.push(self.add2_(&square, &one));
            }
            // A pole inside an argument: `Ei(1/x)`, `atan(1/x)`.
            for u in arguments.iter().filter(|u| {
                has(u, x)
                    && post_order(std::slice::from_ref(*u)).iter().any(|p| {
                        matches!(p.node(), Node::Pow([base, power])
                            if has(base, x) && crate::assume::facts(power).negative() != Some(false))
                    })
            }) {
                let den = self.as_numer_denom(u).1;
                if has(&den, x) {
                    zeros.push(den);
                }
            }
        }
        zeros.extend(branch_cuts::cut_crossings(self, e, x)?);
        let mut seen: Vec<Expr> = vec![];
        zeros.retain(|z| {
            let new = has(z, x) && !seen.contains(z);
            if new {
                seen.push(z.clone());
            }
            new
        });
        Ok(zeros)
    }
    fn known_singularities(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut found: Vec<Expr> = vec![];
        for zero in self.singular_conditions(e, x)? {
            if let Ok(set) = self.solveset_real(&zero, x)
                && let Some(points) = finite_superset(self, &set)
            {
                for s in points {
                    if !has_illegal(&s) && !found.contains(&s) {
                        found.push(s);
                    }
                }
            }
        }
        Ok(found)
    }
    fn interval_singularities(
        &self,
        e: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Vec<Expr>>> {
        let domain = if self.is_lt(a, b) == Some(true) {
            self.interval(a, b, false, false)?
        } else {
            self.interval(b, a, false, false)?
        };
        // The real zeros of `f` that may lie in the interval: a finite
        // solution set as it is (points decidedly outside are dropped by the
        // caller, undecided ones become conditions); otherwise its
        // intersection with the interval, which must be finite.
        let solve = |f: &Expr| -> Option<Expr> {
            let s = self.solveset_real(f, x).ok()?;
            if let Some(points) = finite_superset(self, &s)
                && !points.iter().any(has_illegal)
            {
                return self.finite_set(points, true).ok();
            }
            self.intersect2(&s, &domain).ok()
        };
        let mut sets = vec![];
        for zero in self.singular_conditions(e, x)? {
            sets.push(solve(&zero));
        }
        let mut total = self.empty_set();
        for s in sets {
            let Some(s) = s else {
                return Ok(None);
            };
            total = self.union2(&total, &s)?;
        }
        Ok(match crate::set_node::set_kind(&total) {
            Some(Compound::FiniteSet) => Some(
                self.elements(&total)
                    .iter()
                    .filter(|s| !off_axis(s))
                    .cloned()
                    .collect(),
            ),
            Some(Compound::EmptySet) => Some(vec![]),
            _ => None,
        })
    }
}

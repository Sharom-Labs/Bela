//! The inverse Laplace transform (`sympy/integrals/laplace.py`): the front
//! end `_inverse_laplace_transform`, rational functions by partial
//! fractions, the simple rules, the program rules (time and frequency
//! shift, differentiation in time and frequency) and integration.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyRationalContext as _;
use bela_polytools::prelude::RootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod fast;
pub mod integration;
pub mod irrational;
mod powers;
pub mod rules;

use super::prog::{g, mtch, refunc};
use crate::Result;
use crate::assume::{Fact, ask};
use crate::build::predicates::ExprKind;
use crate::expr::{Expr, Func, Node, Special};
use bela_solvers::ode_helpers as u;

/// The largest `n` for which `s**n*G(s)` is differentiated term by term.
const MAX_DIFF_ORDER: i64 = 32;

/// `(f, cond)`.
pub(crate) type Ilt = (Expr, Expr);

fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsLaplaceInverseContext {
    /// `InverseLaplaceTransform(F, s, t, plane).doit(noconds=False,
    /// simplify=simplify)`.
    fn inverse_laplace_transform(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Ilt>;
}

impl TransformsLaplaceInverseContext for crate::Context {
    fn inverse_laplace_transform(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Ilt> {
        self.check_all([f, s, t])?;
        self.inverse_laplace_transform_(f, s, t, plane, simplify, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceInverseContextInternal {
    /// `InverseLaplaceTransform(F, s, t, plane)` (unevaluated).
    fn inverse_laplace_unevaluated(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Expr>;
    fn ilt_unevaluated(&self, f: &Expr, s: &Expr, t: &Expr, plane: Option<&Expr>) -> Result<Ilt>;
    fn is_rational_function_in(&self, e: &Expr, s: &Expr) -> bool;
    /// `_inverse_laplace_transform(fn, s_, t_, plane, simplify=simplify,
    /// dorational=dorational)`.
    fn inverse_laplace_transform_(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
        dorational: bool,
    ) -> Result<Ilt>;
    /// Invert an unevaluated forward transform of an ordinary function.
    /// Explicit distributions must not acquire an endpoint Heaviside factor.
    fn inverse_laplace_forward_identity(&self, f: &Expr, s: &Expr, t: &Expr)
    -> Result<Option<Ilt>>;
    /// `_inverse_laplace_rational(fn, s, t, plane, simplify=simplify)`.
    fn inverse_laplace_rational(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Ilt>;
    /// `_inverse_laplace_apply_prog_rules(F, s, t, plane)`.
    fn inverse_laplace_apply_prog_rules(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// `_inverse_laplace_diff(f, s, t, plane)`.
    fn inverse_laplace_diff(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// `_inverse_laplace_time_shift(F, s, t, plane)`.
    fn inverse_laplace_time_shift(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// `_inverse_laplace_freq_shift(F, s, t, plane)`.
    fn inverse_laplace_freq_shift(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// `_inverse_laplace_time_diff(F, s, t, plane)`.
    fn inverse_laplace_time_diff(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// `_inverse_laplace_expand(fn, s, t, plane)`.
    fn inverse_laplace_expand(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
    /// The transforms of `f` for each pole of its rational factor alone:
    /// `1/(s*(s - 1)*sqrt(s + 2))` is a difference of two known ones. None unless
    /// all of them are known.
    fn inverse_laplace_by_poles(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>>;
}

impl TransformsLaplaceInverseContextInternal for crate::Context {
    fn inverse_laplace_unevaluated(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Expr> {
        let plane = match plane {
            Some(p) => p.clone(),
            None => super::super::none_sentinel(self, Func::InverseLaplaceTransform),
        };
        self.func_unevaluated(
            Func::InverseLaplaceTransform,
            &[f.clone(), s.clone(), t.clone(), plane],
        )
    }
    fn ilt_unevaluated(&self, f: &Expr, s: &Expr, t: &Expr, plane: Option<&Expr>) -> Result<Ilt> {
        Ok((
            self.inverse_laplace_unevaluated(f, s, t, plane)?,
            self.special(Special::True),
        ))
    }
    fn is_rational_function_in(&self, e: &Expr, s: &Expr) -> bool {
        self.is_expr_kind(e, std::slice::from_ref(s), ExprKind::RationalFunction) == Some(true)
    }
    fn inverse_laplace_transform_(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
        dorational: bool,
    ) -> Result<Ilt> {
        let mut terms_t = vec![];
        let mut conditions = vec![];
        for term in u::add_args(self, fun) {
            let mut term = term;
            if u::has_func(&term, Func::Exp) {
                let ms = self.neg_(s);
                term = self.subs(&self.together(&self.subs(&term, s, &ms)?)?, s, &ms)?;
            }
            let (k, f) = self.as_independent(&term, std::slice::from_ref(s), Some(false));
            let f = powers::combine_powers(self, &f, s);
            let r = if dorational && self.is_rational_function_in(&term, s) {
                self.inverse_laplace_rational(&f, s, t, plane, simplify)?
            } else if let Some(r) = self.inverse_laplace_apply_simple_rules(&f, s, t)? {
                r
            } else if let Some(r) = self.inverse_laplace_forward_identity(&f, s, t)? {
                r
            } else if let Some(r) = self.inverse_laplace_irrational(&f, s, t)? {
                r
            } else if let Some(r) = self.inverse_laplace_expand(&f, s, t, plane)? {
                r
            } else if let Some(r) = self.inverse_laplace_apply_prog_rules(&f, s, t, plane)? {
                r
            } else if u::applied_undefs(&f).iter().any(|x| u::has(x, s)) {
                self.ilt_unevaluated(&f, s, t, plane)?
            } else if let Some(r) =
                self.inverse_laplace_transform_integration(&f, s, t, plane, simplify)?
            {
                r
            } else {
                self.ilt_unevaluated(&f, s, t, plane)?
            };
            let r = if u::has_func(&r.0, Func::InverseLaplaceTransform)
                && let Some(parts) = self.inverse_laplace_by_poles(&f, s, t, plane)?
            {
                parts
            } else {
                r
            };
            terms_t.push(self.mul_(vec![k, r.0]));
            conditions.push(r.1);
        }
        let mut result = self.add_(terms_t);
        if simplify {
            result = self.simplify(
                &result,
                crate::build::simplify_settings::SimplifyOpts {
                    doit: false,
                    ..Default::default()
                },
            )?;
        }
        Ok((result, self.and_or(true, conditions)?))
    }
    fn inverse_laplace_forward_identity(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
    ) -> Result<Option<Ilt>> {
        let Node::Func(Func::LaplaceTransform, args) = f.node() else {
            return Ok(None);
        };
        if args[2] != *s || u::has_func(&args[0], Func::DiracDelta) {
            return Ok(None);
        }
        let source = self.subs(&args[0], &args[1], t)?;
        Ok(Some((
            self.mul_(vec![source, self.heaviside1(t)?]),
            self.special(Special::True),
        )))
    }
    fn inverse_laplace_rational(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Ilt> {
        use crate::risch::poly::poly1;
        let x_ = self.symbol("x_");
        let f = self.apart(fun, Some(s), false)?;
        let mut terms_t = vec![];
        let mut conditions = vec![self.special(Special::True)];
        let heaviside = self.heaviside1(t)?;
        for term in u::add_args(self, &f) {
            let (n, d) = u::numer_denom(self, &term);
            let dc = self.poly_all_coeffs(&poly1(self, &d, s)?)?;
            let dc_lead = dc[0].clone();
            let dc: Vec<Expr> = dc.iter().map(|x| self.div_(x, &dc_lead)).collect();
            let mut nc: Vec<Expr> = self
                .poly_all_coeffs(&poly1(self, &n, s)?)?
                .iter()
                .map(|x| self.div_(x, &dc_lead))
                .collect();
            match dc.len() {
                1 => {
                    let nn = nc.len() as i64 - 1;
                    for (k, c) in nc.into_iter().enumerate() {
                        let delta =
                            self.func(Func::DiracDelta, &[t.clone(), self.int(nn - k as i64)])?;
                        terms_t.push(self.mul_(vec![c, delta]));
                    }
                }
                2 => {
                    let r = self.mul_(vec![
                        nc[0].clone(),
                        u::exp(self, &self.neg_(&self.mul_(vec![dc[1].clone(), t.clone()])))?,
                    ]);
                    terms_t.push(self.mul_(vec![heaviside.clone(), r]));
                }
                3 => {
                    let a = self.div_(&dc[1], &self.int(2));
                    let mut b = self.factor(&self.sub_(&dc[2], &a.powi(2)), &[])?;
                    if nc.len() == 1 {
                        nc.insert(0, self.zero());
                    }
                    let (l, m) = (nc[0].clone(), nc[1].clone());
                    let e_at = u::exp(self, &self.neg_(&self.mul_(vec![a.clone(), t.clone()])))?;
                    let r = if b.is_zero() {
                        // (m*t+l*(1-a*t))*exp(-a*t)
                        self.mul_(vec![
                            self.add_(vec![
                                self.mul_(vec![m.clone(), t.clone()]),
                                self.mul_(vec![
                                    l.clone(),
                                    self.sub_(&self.one(), &self.mul_(vec![a.clone(), t.clone()])),
                                ]),
                            ]),
                            e_at,
                        ])
                    } else {
                        let mut hyp = false;
                        if ask(&b, Fact::Negative) == Some(true) {
                            b = self.neg_(&b);
                            hyp = true;
                        }
                        let ro = self
                            .roots_expr(
                                &self.sub_(&x_.powi(2), &b),
                                std::slice::from_ref(&x_),
                                Default::default(),
                            )?
                            .map(|raw| self.roots_merge(raw))
                            .unwrap_or_default();
                        let b2 = ro[0].0.clone();
                        let bs = self.simplify(&b.sqrt(), Default::default())?;
                        let (fc, fs) = if hyp {
                            (Func::Cosh, Func::Sinh)
                        } else {
                            (Func::Cos, Func::Sin)
                        };
                        // l*exp(-a*t)*cos(b2*t) + (m-a*l)/bs*exp(-a*t)*sin(bs*t)
                        self.add_(vec![
                            self.mul_(vec![
                                l.clone(),
                                e_at.clone(),
                                self.func(fc, &[self.mul_(vec![b2, t.clone()])])?,
                            ]),
                            self.mul_(vec![
                                self.div_(
                                    &self.sub_(&m, &self.mul_(vec![a.clone(), l.clone()])),
                                    &bs,
                                ),
                                e_at,
                                self.func(fs, &[self.mul_(vec![bs.clone(), t.clone()])])?,
                            ]),
                        ])
                    };
                    terms_t.push(self.mul_(vec![heaviside.clone(), r]));
                }
                _ => {
                    let (ft, cond) =
                        self.inverse_laplace_transform_(&term, s, t, plane, simplify, false)?;
                    terms_t.push(ft);
                    conditions.push(cond);
                }
            }
        }
        let mut result = self.add_(terms_t);
        if simplify {
            result = self.simplify(
                &result,
                crate::build::simplify_settings::SimplifyOpts {
                    doit: false,
                    ..Default::default()
                },
            )?;
        }
        Ok((result, self.and_or(true, conditions)?))
    }
    fn inverse_laplace_apply_prog_rules(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        if let Some(r) = self.inverse_laplace_time_shift(f, s, t, plane)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.inverse_laplace_freq_shift(f, s, t, plane)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.inverse_laplace_time_diff(f, s, t, plane)? {
            return Ok(Some(r));
        }
        if let Some(r) = self.inverse_laplace_diff(f, s, t, plane)? {
            return Ok(Some(r));
        }
        self.inverse_laplace_irrational(f, s, t)
    }
    fn inverse_laplace_diff(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        let a = u::wild(self, "a", std::slice::from_ref(s))?;
        let n = u::wild(self, "n", std::slice::from_ref(s))?;
        let gw = u::wild(self, "g", &[])?;
        let d = self.derivative_(&gw, vec![(s.clone(), n.clone())], false)?;
        let pat = self.mul_(vec![a.clone(), d]);
        if let Some(ma) = mtch(self, f, &pat)? {
            let nv = g(&ma, &n);
            if ask(&nv, Fact::Integer) == Some(true) {
                let (r, c) =
                    self.inverse_laplace_transform_(&g(&ma, &gw), s, t, plane, false, false)?;
                return Ok(Some((self.mul_(vec![self.pow_(&self.neg_(t), &nv), r]), c)));
            }
        }
        Ok(None)
    }
    fn inverse_laplace_time_shift(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        let a = u::wild(self, "a", std::slice::from_ref(s))?;
        let gw = u::wild(self, "g", &[])?;
        if !u::has(f, s) {
            return Ok(Some((
                self.mul_(vec![
                    f.clone(),
                    self.func(Func::DiracDelta, std::slice::from_ref(t))?,
                ]),
                self.special(Special::True),
            )));
        }
        if !u::has_func(f, Func::Exp) {
            return Ok(None);
        }
        let eas = u::exp(self, &self.mul_(vec![a.clone(), s.clone()]))?;
        if let Some(ma1) = mtch(self, f, &eas)? {
            let av = g(&ma1, &a);
            if ask(&av, Fact::Negative) == Some(true) {
                return Ok(Some((
                    self.func(Func::DiracDelta, &[self.add_(vec![t.clone(), av])])?,
                    self.special(Special::True),
                )));
            }
            return self.ilt_unevaluated(f, s, t, plane).map(Some);
        }
        if let Some(ma1) = mtch(self, f, &self.mul_(vec![eas, gw.clone()]))? {
            let av = g(&ma1, &a);
            if ask(&av, Fact::Negative) == Some(true) {
                let t2 = self.add_(vec![t.clone(), av]);
                return self
                    .inverse_laplace_transform_(&g(&ma1, &gw), s, &t2, plane, false, true)
                    .map(Some);
            }
            return self.ilt_unevaluated(f, s, t, plane).map(Some);
        }
        Ok(None)
    }
    fn inverse_laplace_freq_shift(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        if !u::has(f, s) {
            return Ok(Some((
                self.mul_(vec![
                    f.clone(),
                    self.func(Func::DiracDelta, std::slice::from_ref(t))?,
                ]),
                self.special(Special::True),
            )));
        }
        let args = u::args(f);
        if args.len() == 1 {
            let a = u::wild(self, "a", std::slice::from_ref(s))?;
            if let Some(ma) = mtch(self, &args[0], &self.sub_(s, &a))? {
                let av = g(&ma, &a);
                let re_a = self.func(Func::Re, std::slice::from_ref(&av))?;
                if ask(&re_a, Fact::Positive) == Some(true) {
                    let fs = refunc(self, f, std::slice::from_ref(s))?;
                    return Ok(Some((
                        self.mul_(vec![
                            u::exp(self, &self.mul_(vec![av, t.clone()]))?,
                            self.inverse_laplace_unevaluated(&fs, s, t, plane)?,
                        ]),
                        self.special(Special::True),
                    )));
                }
            }
        }
        Ok(None)
    }
    fn inverse_laplace_time_diff(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        let n = u::wild(self, "n", std::slice::from_ref(s))?;
        let gw = u::wild(self, "g", &[])?;
        let pat = self.mul_(vec![self.pow_(s, &n), gw.clone()]);
        if let Some(ma1) = mtch(self, f, &pat)? {
            let nv = g(&ma1, &n);
            if ask(&nv, Fact::Integer) == Some(true) && ask(&nv, Fact::Positive) == Some(true) {
                // `t` is `t - a` below a time shift: work in a plain variable.
                let x = self.dummy(Some("t"), &[(Fact::Real, true)], None)?;
                let (r, c) =
                    self.inverse_laplace_transform_(&g(&ma1, &gw), s, &x, plane, false, true)?;
                let h = self.heaviside1(&x)?;
                let r = self.replace_pattern(&r, &h, &self.one(), None, false)?.0;
                if u::has_func(&r, Func::InverseLaplaceTransform) {
                    let dr = self.derivative_(&r, vec![(x.clone(), nv)], true)?;
                    return Ok(Some((self.subs(&dr, &x, t)?, c)));
                }
                let Some(order) = nv.as_number().and_then(u::num_to_i64) else {
                    return Ok(None);
                };
                if order > MAX_DIFF_ORDER
                    || u::has_func(&r, Func::DiracDelta)
                    || u::has_func(&r, Func::Heaviside)
                {
                    return Ok(None);
                }
                // s**n*G(s) is the transform of the n-th derivative of
                // Heaviside(t)*r(t): each value r^(k)(0+) that isn't zero
                // leaves DiracDelta^(n-1-k)(t).
                let mut terms = vec![];
                let mut conditions = vec![c];
                let mut d = r;
                for k in 0..order {
                    let Some((at0, condition)) = powers::value_at_zero(self, &d, &x)? else {
                        return Ok(None);
                    };
                    conditions.push(condition);
                    let delta =
                        self.func(Func::DiracDelta, &[x.clone(), self.int(order - 1 - k)])?;
                    terms.push(self.mul_(vec![at0, delta]));
                    d = self.derivative_(&d, vec![(x.clone(), self.one())], true)?;
                }
                terms.push(self.mul_(vec![h, d]));
                return Ok(Some((
                    self.subs(&self.add_(terms), &x, t)?,
                    self.and_or(true, conditions)?,
                )));
            }
        }
        Ok(None)
    }
    fn inverse_laplace_expand(
        &self,
        fun: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        use crate::build::expand::Hints;
        if is_add(fun) {
            return Ok(None);
        }
        let go = |r: &Expr| {
            self.inverse_laplace_transform_(r, s, t, plane, false, true)
                .map(Some)
        };
        let r = self.expand_hints(
            fun,
            &Hints {
                deep: false,
                ..Default::default()
            },
        )?;
        if is_add(&r) {
            return go(&r);
        }
        let r = u::expand_mul(self, fun);
        if is_add(&r) {
            return go(&r);
        }
        let mut r = self.expand(fun)?;
        if is_add(&r) {
            return go(&r);
        }
        if self.is_rational_function_in(fun, s) {
            r = self.doit(&self.apart(fun, Some(s), false)?)?;
        }
        if is_add(&r) {
            return go(&r);
        }
        Ok(None)
    }
    fn inverse_laplace_by_poles(
        &self,
        f: &Expr,
        s: &Expr,
        t: &Expr,
        plane: Option<&Expr>,
    ) -> Result<Option<Ilt>> {
        let Node::Mul(factors) = f.node() else {
            return Ok(None);
        };
        let (rational, rest): (Vec<Expr>, Vec<Expr>) = factors
            .iter()
            .cloned()
            .partition(|e| self.is_rational_function_in(e, s));
        if rational.is_empty() || rest.is_empty() {
            return Ok(None);
        }
        let parts = self.doit(&self.apart(&self.mul_(rational), Some(s), false)?)?;
        let Node::Add(parts) = parts.node() else {
            return Ok(None);
        };
        let rest = self.mul_(rest);
        let (mut sum, mut conditions) = (vec![], vec![]);
        for part in parts.iter() {
            let part = self.mul_(vec![part.clone(), rest.clone()]);
            let (value, condition) =
                self.inverse_laplace_transform_(&part, s, t, plane, false, false)?;
            if u::has_func(&value, Func::InverseLaplaceTransform) {
                return Ok(None);
            }
            sum.push(value);
            conditions.push(condition);
        }
        Ok(Some((self.add_(sum), self.and_or(true, conditions)?)))
    }
}

//! `_inverse_laplace_transform_integration`: the inverse Laplace transform
//! as an inverse Mellin transform (by the change of variables `x =
//! exp(-t)`), or by the inversion integral (`meijerint_inversion`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::super::lts_gts;
use super::Ilt;
use crate::assume::{Fact, ask};
use crate::build::predicates::ExprKind;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::risch::poly::poly1;
use crate::transforms::{Hints, TErr, Value};
use crate::traverse::post_order;
use crate::{Error, Result};
use bela_solvers::ode_helpers as u;

/// Whether a method that ends with this error doesn't apply: it met a relation
/// between parameters that it can't decide, or a form that it doesn't handle.
/// The transform is unevaluated then.
pub(in crate::transforms::laplace) fn gives_up(e: &Error) -> bool {
    matches!(
        e,
        Error::NotImplemented(_)
            | Error::Unsupported(_)
            | Error::Type(_)
            | Error::RelationalTruth(_)
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceInverseIntegrationContextInternal {
    /// `_inverse_laplace_transform_integration(F, s, t_, plane,
    /// simplify=simplify)`.
    fn inverse_laplace_transform_integration(
        &self,
        big_f: &Expr,
        s: &Expr,
        t_: &Expr,
        _plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Option<Ilt>>;
    /// The inverse Mellin transform of `big_f` at `exp(-t)`, for real `t`, if it
    /// is one-sided: with every pole to the left of the line, `gamma(s)` is the
    /// two-sided transform of `exp(-exp(-t))`, but not a one-sided one.
    fn inverse_laplace_by_mellin(&self, big_f: &Expr, s: &Expr, t: &Expr) -> Result<Option<Ilt>>;
    /// The result of either integral, at `t = t_`, with real exponents.
    fn finish_integration(
        &self,
        f: &Expr,
        cond: Expr,
        t: &Expr,
        t_: &Expr,
        simplify: bool,
    ) -> Result<Ilt>;
    /// Whether `f` is seen to vanish for `t < 0`, as the inverse of a one-sided
    /// transform does.
    fn is_one_sided(&self, f: &Expr, t: &Expr) -> Result<bool>;
    /// Whether a logarithm or fractional power has a polynomial argument whose
    /// cut may cross every right half-plane: one of degree 3 or more, or with a
    /// leading coefficient not known to be positive. Such a function is not a
    /// Laplace transform.
    fn cut_reaches_infinity(&self, f: &Expr, s: &Expr) -> bool;
    /// `f.replace(Piecewise, pw_simp)`: a Piecewise from hyperexpand as
    /// Heaviside functions.
    fn laplace_pw_simp(&self, f: &Expr, t: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceInverseIntegrationContextInternal for crate::Context {
    fn inverse_laplace_transform_integration(
        &self,
        big_f: &Expr,
        s: &Expr,
        t_: &Expr,
        plane: Option<&Expr>,
        simplify: bool,
    ) -> Result<Option<Ilt>> {
        let t = self.dummy(Some("t"), &[(Fact::Real, true)], None)?;
        if self.cut_reaches_infinity(big_f, s) {
            return Ok(None);
        }
        let mut big_f = big_f.clone();
        if self.is_rational_function_in(&big_f, s) {
            big_f = self.apart(&big_f, Some(s), false)?;
        }
        if matches!(big_f.node(), Node::Add(_)) {
            return self
                .inverse_laplace_transform_(&big_f, s, t_, plane, simplify, false)
                .map(Some);
        }
        if let Some((f, cond)) = self.inverse_laplace_by_mellin(&big_f, s, &t)? {
            return self
                .finish_integration(&f, cond, &t, t_, simplify)
                .map(Some);
        }
        let f = match self.meijerint_inversion(&big_f, s, &t) {
            Ok(Some(f)) => f,
            Ok(None) => return Ok(None),
            Err(e) if gives_up(&e) => return Ok(None),
            Err(e) => return Err(e),
        };
        let (f, cond) = match f.node() {
            Node::Func(Func::Piecewise, pairs) => {
                let (f, c) = (pairs[0].args()[0].clone(), pairs[0].args()[1].clone());
                if u::has_integral(&f) {
                    return Ok(None);
                }
                (f, c)
            }
            _ => (f, self.special(Special::True)),
        };
        let f = self.laplace_pw_simp(&f, &t)?;
        if !self.is_one_sided(&f, &t)? {
            return Ok(None);
        }
        self.finish_integration(&f, cond, &t, t_, simplify)
            .map(Some)
    }
    fn inverse_laplace_by_mellin(&self, big_f: &Expr, s: &Expr, t: &Expr) -> Result<Option<Ilt>> {
        let oo = self.special(Special::Infinity);
        let exp_mt = u::exp(self, &self.neg_(t))?;
        let args = [
            big_f.clone(),
            s.clone(),
            exp_mt.clone(),
            crate::transforms::none_sentinel(self, Func::InverseMellinTransform),
            oo,
        ];
        let hints = Hints {
            needeval: Some(true),
            noconds: Some(false),
            ..Default::default()
        };
        let (f, cond) = match self.transform_doit_(Func::InverseMellinTransform, &args, &hints) {
            Ok(Value::Cond(f, c)) => (f, c),
            Ok(Value::Plain(f)) => (f, self.special(Special::True)),
            Ok(_) => unreachable!("an inverse Mellin transform"),
            Err(TErr::Transform(..)) => return Ok(None),
            Err(e) => {
                let e = e.into();
                return if gives_up(&e) { Ok(None) } else { Err(e) };
            }
        };
        let uu = self.dummy(Some("u"), &[], None)?;
        // simp_heaviside
        let f = self.replace_walk(&f, false, &mut |n: &Expr| {
            let Node::Func(Func::Heaviside, v) = n.node() else {
                return Ok(None);
            };
            let arg = &v[0];
            let h0 = v.get(1).cloned().unwrap_or_else(|| u::rat(self, 1, 2));
            let a = self.subs(arg, &exp_mt, &uu)?;
            if u::has(&a, t) {
                return Ok(Some(self.func(Func::Heaviside, &[arg.clone(), h0])?));
            }
            let rel = self.solve_inequality_(
                &self.relational(Compound::StrictGreaterThan, &a, &self.zero())?,
                &uu,
                false,
            )?;
            let (lts, gts) = lts_gts(&rel);
            if lts == uu {
                let k = u::log(self, &gts)?;
                Ok(Some(self.func(
                    Func::Heaviside,
                    &[self.add_(vec![t.clone(), k]), h0],
                )?))
            } else {
                let k = u::log(self, &lts)?;
                Ok(Some(self.func(
                    Func::Heaviside,
                    &[self.neg_(&self.add_(vec![t.clone(), k])), h0],
                )?))
            }
        })?;
        Ok(self.is_one_sided(&f, t)?.then_some((f, cond)))
    }
    fn finish_integration(
        &self,
        f: &Expr,
        cond: Expr,
        t: &Expr,
        t_: &Expr,
        simplify: bool,
    ) -> Result<Ilt> {
        if u::is_func(f, Func::Piecewise) {
            return Ok((self.subs(f, t, t_)?, cond));
        }
        // simp_exp
        let f = self.replace_walk(f, false, &mut |n: &Expr| {
            let Node::Func(Func::Exp, v) = n.node() else {
                return Ok(None);
            };
            Ok(Some(self.expand_complex_pub(&u::exp(self, &v[0])?)))
        })?;
        Ok((
            self.transform_simplify(&self.subs(&f, t, t_)?, simplify)?,
            cond,
        ))
    }
    fn is_one_sided(&self, f: &Expr, t: &Expr) -> Result<bool> {
        let undecided = self.dummy(Some("h"), &[], None)?;
        let before = self.replace_walk(f, false, &mut |n: &Expr| {
            let Node::Func(func @ (Func::Heaviside | Func::DiracDelta), v) = n.node() else {
                return Ok(None);
            };
            let impulse = *func == Func::DiracDelta;
            let from = self.sub_(&v[0], t);
            let to = self.add_(vec![v[0].clone(), t.clone()]);
            Ok(Some(
                if !u::has(&from, t) && ask(&from, Fact::ExtendedNonpositive) == Some(true) {
                    self.zero()
                } else if !u::has(&to, t) && ask(&to, Fact::ExtendedNonnegative) == Some(true) {
                    if impulse { self.zero() } else { self.one() }
                } else {
                    undecided.clone()
                },
            ))
        })?;
        Ok(before.is_zero() || self.expand(&before)?.is_zero())
    }
    fn cut_reaches_infinity(&self, f: &Expr, s: &Expr) -> bool {
        post_order(std::slice::from_ref(f)).iter().any(|n| {
            // The exponent may be an integer.
            let mut integral_power = false;
            let base = match n.node() {
                Node::Pow([b, e]) if ask(e, Fact::Integer) != Some(true) => {
                    integral_power = ask(e, Fact::Integer).is_none();
                    b
                }
                Node::Func(Func::Log, a) => &a[0],
                _ => return false,
            };
            u::has(base, s)
                && self.is_expr_kind(base, std::slice::from_ref(s), ExprKind::Polynomial)
                    == Some(true)
                && poly1(self, base, s)
                    .and_then(|p| self.poly_all_coeffs(&p))
                    .is_ok_and(|c| match integral_power {
                        true => ask(&c[0], Fact::Negative) == Some(true),
                        false => c.len() > 3 || ask(&c[0], Fact::Positive) != Some(true),
                    })
        })
    }
    fn laplace_pw_simp(&self, f: &Expr, t: &Expr) -> Result<Expr> {
        self.replace_walk(f, false, &mut |n: &Expr| {
            let Node::Func(Func::Piecewise, args) = n.node() else {
                return Ok(None);
            };
            if args.len() != 3 {
                return Ok(None);
            }
            let Node::Func(Func::Meijerg, g) = args[2].args()[0].node() else {
                return Err(Error::Unsupported(
                    "pw_simp of a Piecewise without a meijerg".into(),
                ));
            };
            let arg = g[2].clone();
            let (coeff, exponent) = crate::meijer::get_coeff_exp(self, &arg, t)?;
            let e1 = args[0].args()[0].clone();
            let e2 = args[1].args()[0].clone();
            let te = self.pow_(t, &exponent);
            let ac = self.div_(&self.one(), &self.func(Func::Abs, &[coeff])?);
            Ok(Some(self.add_(vec![
                self.mul_(vec![self.heaviside1(&self.sub_(&ac, &te))?, e1]),
                self.mul_(vec![self.heaviside1(&self.sub_(&te, &ac))?, e2]),
            ])))
        })
    }
}

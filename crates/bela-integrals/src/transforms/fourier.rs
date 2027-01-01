//! The Fourier, sine, cosine and Hankel transforms
//! (`sympy/integrals/transforms.py`): definite integrals over the real
//! axis or the positive reals, by `integrate`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{TErr, TResult, has_integral, transform_name};
use crate::assume::{Fact, facts};
use crate::expr::{Compound, Expr, Func, Node, Special};

/// `_fourier_transform(f, x, k, a, b, name, simplify)` in the compatibility API.
pub fn fourier_kernel(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    k: &Expr,
    factors: [Expr; 2],
    name: &str,
    simplify: bool,
) -> crate::Result<(Expr, Expr)> {
    c.integrate_fourier_kernel(f, x, k, factors, "Fourier", simplify)
        .map_err(|e| match e {
            TErr::Transform(_, message) => crate::Error::NotImplemented(format!(
                "{}{name} Transform could not be computed: {message}.",
                super::TRANSFORM_ERROR
            )),
            other => other.into(),
        })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsFourierContext {
    /// `IntegralTransform.as_integral` (`rewrite('Integral')`).
    fn transform_as_integral(&self, e: &Expr) -> crate::Result<Option<Expr>>;
}

impl TransformsFourierContext for crate::Context {
    fn transform_as_integral(&self, e: &Expr) -> crate::Result<Option<Expr>> {
        let Node::Func(kind, args) = e.node() else {
            return Ok(None);
        };
        if !kind.is_transform() {
            return Ok(None);
        }
        let (f, x, k) = (&args[0], &args[1], &args[2]);
        let oo = self.special(Special::Infinity);
        let noo = self.special(Special::NegativeInfinity);
        let i = self.special(Special::ImaginaryUnit);
        let integral = |g: Expr, lims: Vec<Expr>| self.integral_(&g, vec![self.tuple(&lims)?]);
        Ok(Some(match kind {
            Func::MellinTransform => integral(
                self.mul_(vec![f.clone(), self.pow_(x, &self.sub_(k, &self.one()))]),
                vec![x.clone(), self.zero(), oo],
            )?,
            Func::InverseMellinTransform | Func::InverseLaplaceTransform => {
                let c = super::inverse_mellin::contour_c(self, *kind);
                let ioo = self.mul_(vec![i.clone(), oo]);
                let kernel = if *kind == Func::InverseMellinTransform {
                    self.pow_(k, &self.neg_(x))
                } else {
                    self.func(Func::Exp, &[self.mul_(vec![x.clone(), k.clone()])])?
                };
                let int = integral(
                    self.mul_(vec![f.clone(), kernel]),
                    vec![
                        x.clone(),
                        self.sub_(&c, &ioo),
                        self.add_(vec![c.clone(), ioo]),
                    ],
                )?;
                let two_pi_i = self.mul_(vec![self.int(2), self.special(Special::Pi), i]);
                self.div_(&int, &two_pi_i)
            }
            Func::FourierTransform | Func::InverseFourierTransform => {
                let (a, b) = self.fourier_a_b(*kind);
                let kernel =
                    self.func(Func::Exp, &[self.mul_(vec![b, i, x.clone(), k.clone()])])?;
                integral(
                    self.mul_(vec![a, f.clone(), kernel]),
                    vec![x.clone(), noo, oo],
                )?
            }
            Func::SineTransform
            | Func::InverseSineTransform
            | Func::CosineTransform
            | Func::InverseCosineTransform => {
                let (a, b) = self.sine_cosine_a_b();
                let kernel = self.func(
                    Self::sine_cosine_kernel(*kind),
                    &[self.mul_(vec![b, x.clone(), k.clone()])],
                )?;
                integral(
                    self.mul_(vec![a, f.clone(), kernel]),
                    vec![x.clone(), self.zero(), oo],
                )?
            }
            Func::HankelTransform | Func::InverseHankelTransform => {
                let j = self.func(
                    Func::Besselj,
                    &[args[3].clone(), self.mul_(vec![k.clone(), x.clone()])],
                )?;
                integral(
                    self.mul_(vec![f.clone(), j, x.clone()]),
                    vec![x.clone(), self.zero(), oo],
                )?
            }
            Func::LaplaceTransform => {
                let kernel = self.func(
                    Func::Exp,
                    &[self.neg_(&self.mul_(vec![k.clone(), x.clone()]))],
                )?;
                integral(
                    self.mul_(vec![f.clone(), kernel]),
                    vec![x.clone(), self.zero(), oo],
                )?
            }
            _ => return Ok(None),
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsFourierContextInternal {
    /// `FourierTypeTransform.a()` and `.b()`.
    fn fourier_a_b(&self, f: Func) -> (Expr, Expr);
    /// `SineCosineTypeTransform.a()` and `.b()`.
    fn sine_cosine_a_b(&self) -> (Expr, Expr);
    /// `_kern` of a sine or cosine transform.
    fn sine_cosine_kernel(f: Func) -> Func;
    /// The first piece of a `Piecewise` integral, or why there is none.
    fn transform_first_piece(&self, name: &'static str, big_f: &Expr) -> TResult<(Expr, Expr)>;
    /// `integrate(f, (x, lo, oo))`.
    fn transform_integrate(&self, f: &Expr, x: &Expr, lo: Expr) -> TResult<Expr>;
    /// `_fourier_transform(f, x, k, a, b, name, simplify)`.
    fn fourier_transform_(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)>;
    fn integrate_fourier_kernel(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        factors: [Expr; 2],
        name: &'static str,
        simplify: bool,
    ) -> TResult<(Expr, Expr)>;
    /// The transform `r`, found under the condition `c` on `k`, for `k` of
    /// either sign. The integral is often computed for `k > 0` only:
    /// `pi*exp(-2*pi*k)` for `1/(x**2 + 1)`, whose transform is
    /// `pi*exp(-2*pi*Abs(k))`.
    fn fourier_both_signs(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
        found: (Expr, Expr),
    ) -> TResult<(Expr, Expr)>;
    /// `_sine_cosine_transform(f, x, k, a, b, K, name, simplify)`.
    fn sine_cosine_transform_(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)>;
    /// `_hankel_transform(f, r, k, nu, name, simplify)`.
    fn hankel_transform_(
        &self,
        kind: Func,
        f: &Expr,
        r: &Expr,
        k: &Expr,
        nu: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)>;
}

impl TransformsFourierContextInternal for crate::Context {
    fn fourier_a_b(&self, f: Func) -> (Expr, Expr) {
        let two_pi = self.mul_(vec![self.int(2), self.special(Special::Pi)]);
        match f {
            Func::FourierTransform => (self.one(), self.neg_(&two_pi)),
            _ => (self.one(), two_pi),
        }
    }
    fn sine_cosine_a_b(&self) -> (Expr, Expr) {
        let a = self.div_(
            &self.pow_(&self.int(2), &self.half()),
            &self.pow_(&self.special(Special::Pi), &self.half()),
        );
        (a, self.one())
    }
    fn sine_cosine_kernel(f: Func) -> Func {
        match f {
            Func::SineTransform | Func::InverseSineTransform => Func::Sin,
            _ => Func::Cos,
        }
    }
    fn transform_first_piece(&self, name: &'static str, big_f: &Expr) -> TResult<(Expr, Expr)> {
        let Node::Func(Func::Piecewise, pieces) = big_f.node() else {
            return Err(TErr::Transform(name, "could not compute integral".into()));
        };
        let (r, c) = match pieces[0].node() {
            Node::Compound(Compound::ExprCondPair, p) => (p[0].clone(), p[1].clone()),
            _ => return Err(TErr::Transform(name, "could not compute integral".into())),
        };
        if has_integral(&r) {
            return Err(TErr::Transform(name, "integral in unexpected form".into()));
        }
        Ok((r, c))
    }
    fn transform_integrate(&self, f: &Expr, x: &Expr, lo: Expr) -> TResult<Expr> {
        let limits = self.tuple(&[x.clone(), lo, self.special(Special::Infinity)])?;
        Ok(crate::integral::exceptional::suspended(|| {
            self.integrate_limits(f, &[limits])
        })?)
    }
    fn fourier_transform_(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)> {
        let (a, b) = self.fourier_a_b(kind);
        let found =
            self.integrate_fourier_kernel(f, x, k, [a, b], transform_name(kind), simplify)?;
        self.fourier_both_signs(kind, f, x, k, simplify, found)
    }
    fn integrate_fourier_kernel(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        [a, b]: [Expr; 2],
        name: &'static str,
        simplify: bool,
    ) -> TResult<(Expr, Expr)> {
        let i = self.special(Special::ImaginaryUnit);
        let kernel = self.func(Func::Exp, &[self.mul_(vec![b, i, x.clone(), k.clone()])])?;
        let noo = self.special(Special::NegativeInfinity);
        let big_f =
            self.transform_integrate(&self.mul_(vec![a, f.clone(), kernel]), x, noo.clone())?;
        if !has_integral(&big_f) {
            return Ok((
                self.transform_simplify(&big_f, simplify)?,
                self.special(Special::True),
            ));
        }
        let integral_f = self.transform_integrate(f, x, noo)?;
        if matches!(
            integral_f.node(),
            Node::Special(Special::NegativeInfinity | Special::Infinity | Special::NaN)
        ) || has_integral(&integral_f)
        {
            return Err(TErr::Transform(
                name,
                "function not integrable on real axis".into(),
            ));
        }
        let (r, c) = self.transform_first_piece(name, &big_f)?;
        let r = self.transform_simplify(&r, simplify)?;
        Ok((r, c))
    }
    fn fourier_both_signs(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
        (r, c): (Expr, Expr),
    ) -> TResult<(Expr, Expr)> {
        let known = facts(k);
        if matches!(c.node(), Node::Special(Special::True))
            || known.positive() == Some(true)
            || known.negative() == Some(true)
            || known.zero() == Some(true)
        {
            return Ok((r, c));
        }
        let p = self.dummy(Some("p"), &[(Fact::Positive, true)], None)?;
        let minus_p = self.neg_(&p);
        let (above, when_above) = self.fourier_transform_(kind, f, x, &p, simplify)?;
        let (below, when_below) = self.fourier_transform_(kind, f, x, &minus_p, simplify)?;
        let same = |u: &Expr, v: &Expr| -> crate::Result<bool> {
            Ok(u == v
                || self
                    .simplify(&self.sub_(u, v), Default::default())?
                    .is_zero())
        };
        if same(&self.subs_(&r, k, &minus_p)?, &below)? {
            return Ok((r, c));
        }
        let size = self.func_(Func::Abs, vec![k.clone()]);
        let condition = self.and_or(
            true,
            vec![
                self.subs_(&when_above, &p, &size)?,
                self.subs_(&when_below, &p, &size)?,
            ],
        )?;
        if same(&above, &below)? {
            return Ok((self.subs_(&above, &p, &size)?, condition));
        }
        let zero = self.zero();
        let positive = self.relational(Compound::StrictGreaterThan, k, &zero)?;
        let negative = self.relational(Compound::StrictLessThan, k, &zero)?;
        // Equal limits at zero belong to either formula. Otherwise the
        // transform jumps there and is left as it is.
        let (at_above, at_below) = (
            self.subs_(&above, &p, &zero)?,
            self.subs_(&below, &p, &zero)?,
        );
        let truth = self.special(Special::True);
        let mut pieces = vec![(self.subs_(&above, &p, k)?, positive)];
        let below = self.subs_(&below, &p, &self.neg_(k))?;
        if facts(&at_above).finite() == Some(true) && at_above == at_below {
            pieces.push((below, truth));
        } else {
            pieces.push((below, negative));
            let held = self.func_(kind, vec![f.clone(), x.clone(), k.clone()]);
            pieces.push((held, truth));
        }
        Ok((self.piecewise(pieces, true), condition))
    }
    fn sine_cosine_transform_(
        &self,
        kind: Func,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)> {
        let name = transform_name(kind);
        let (a, b) = self.sine_cosine_a_b();
        let kern = Self::sine_cosine_kernel(kind);
        let raw = |frequency: &Expr| -> TResult<(Expr, Expr)> {
            let kernel = self.func(
                kern,
                &[self.mul_(vec![b.clone(), x.clone(), frequency.clone()])],
            )?;
            let integrand = self.mul_(vec![a.clone(), f.clone(), kernel]);
            let integral = self.transform_integrate(&integrand, x, self.zero())?;
            if !has_integral(&integral) {
                return Ok((
                    self.transform_simplify(&integral, simplify)?,
                    self.boolean(true),
                ));
            }
            let (r, c) = self.transform_first_piece(name, &integral)?;
            Ok((self.transform_simplify(&r, simplify)?, c))
        };
        let reflect = |value: Expr| {
            if kern == Func::Sin {
                self.neg_(&value)
            } else {
                value
            }
        };
        let known = facts(k);
        if known.negative() == Some(true) {
            let (value, cond) = raw(&self.neg_(k))?;
            return Ok((reflect(value), cond));
        }
        if known.nonnegative() == Some(true) || known.real() != Some(true) {
            return raw(k);
        }

        // The definite-integral tables often provide just the positive
        // frequency formula. The kernel proves its parity; it says nothing
        // about convergence at zero, so compute that fiber independently.
        let p = self.dummy(Some("frequency"), &[(Fact::Positive, true)], None)?;
        let (above, cond) = raw(&p)?;
        let minus_p = self.neg_(&p);
        let symmetric = self.subs_(&above, &p, &minus_p)? == reflect(above.clone())
            && self.subs_(&cond, &p, &minus_p)? == cond;
        let size = if symmetric {
            k.clone()
        } else {
            self.func(Func::Abs, &[k.clone()])?
        };
        let mut value = self.subs_(&above, &p, &size)?;
        if !symmetric && kern == Func::Sin {
            value = self.mul_(vec![self.func(Func::Sign, &[k.clone()])?, value]);
        }
        let mut condition = self.subs_(&cond, &p, &size)?;
        let zero = self.zero();
        let at_zero = self.relational(Compound::Equality, k, &zero)?;
        let held = self.func_(kind, vec![f.clone(), x.clone(), k.clone()]);
        let at_origin = if kern == Func::Sin {
            Some((zero.clone(), self.boolean(true)))
        } else {
            raw(&zero).ok()
        };
        let mut intrinsic = held.clone();
        if let Some((at, when)) = at_origin {
            if self.subs_(&value, k, &zero)? == at && self.subs_(&condition, k, &zero)? == when {
                return Ok((value, condition));
            }
            condition = self.and_or(
                false,
                vec![
                    self.and_or(true, vec![self.not(&at_zero)?, condition])?,
                    self.and_or(true, vec![at_zero.clone(), when.clone()])?,
                ],
            )?;
            intrinsic = self.piecewise(vec![(at, when), (held, self.boolean(true))], true);
        } else {
            condition = self.and_or(true, vec![self.not(&at_zero)?, condition])?;
        }
        Ok((
            self.piecewise(
                vec![(intrinsic, at_zero), (value, self.boolean(true))],
                true,
            ),
            condition,
        ))
    }
    fn hankel_transform_(
        &self,
        kind: Func,
        f: &Expr,
        r: &Expr,
        k: &Expr,
        nu: &Expr,
        simplify: bool,
    ) -> TResult<(Expr, Expr)> {
        let name = transform_name(kind);
        let j = self.func(
            Func::Besselj,
            &[nu.clone(), self.mul_(vec![k.clone(), r.clone()])],
        )?;
        let big_f =
            self.transform_integrate(&self.mul_(vec![f.clone(), j, r.clone()]), r, self.zero())?;
        if !has_integral(&big_f) {
            return Ok((
                self.transform_simplify(&big_f, simplify)?,
                self.special(Special::True),
            ));
        }
        let (res, c) = self.transform_first_piece(name, &big_f)?;
        Ok((self.transform_simplify(&res, simplify)?, c))
    }
}

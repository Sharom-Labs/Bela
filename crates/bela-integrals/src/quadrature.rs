//! Gaussian quadrature rules (`sympy/integrals/quadrature.py`): the
//! points and weights of the Gauss-Legendre, Laguerre, Hermite,
//! generalized Laguerre, Chebyshev, Jacobi and Lobatto rules, to
//! `n_digits` significant digits.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::NamedOrthopolyContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::RootofEvalfContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::orthopoly_data::OrthoKind;
use bela_polys::domain::Coef;
use bela_polys_roots::dup_isolate_real_roots_sqf_blackbox;
use bela_polytools::poly::{Poly, poly_err};
use bela_polytools::rootof::evalf::Interval;

/// The points and the weights of a rule.
pub type Rule = (Vec<Expr>, Vec<Expr>);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuadratureContext {
    /// `gauss_legendre(n, n_digits)`.
    fn gauss_legendre(&self, n: i64, n_digits: i64) -> Result<Rule>;
    /// `gauss_laguerre(n, n_digits)`.
    fn gauss_laguerre(&self, n: i64, n_digits: i64) -> Result<Rule>;
    /// `gauss_hermite(n, n_digits)`.
    fn gauss_hermite(&self, n: i64, n_digits: i64) -> Result<Rule>;
    /// `gauss_gen_laguerre(n, alpha, n_digits)`.
    fn gauss_gen_laguerre(&self, n: i64, alpha: &Expr, n_digits: i64) -> Result<Rule>;
    /// `gauss_chebyshev_t(n, n_digits)`.
    fn gauss_chebyshev_t(&self, n: i64, n_digits: i64) -> Result<Rule>;
    /// `gauss_chebyshev_u(n, n_digits)`.
    fn gauss_chebyshev_u(&self, n: i64, n_digits: i64) -> Result<Rule>;
    /// `gauss_jacobi(n, alpha, beta, n_digits)`.
    fn gauss_jacobi(&self, n: i64, alpha: &Expr, beta: &Expr, n_digits: i64) -> Result<Rule>;
    /// `gauss_lobatto(n, n_digits)`: the interior points and weights; the
    /// end points are `-1` and `1` with weight `2/(n*(n-1))`.
    fn gauss_lobatto(&self, n: i64, n_digits: i64) -> Result<(Rule, Expr)>;
}

impl QuadratureContext for crate::Context {
    fn gauss_legendre(&self, n: i64, n_digits: i64) -> Result<Rule> {
        let x = self.dummy(Some("x"), &[], None)?;
        let p = self.quad_poly(OrthoKind::Legendre, n, &x, &[])?;
        let pd = self.poly_diff(&p, 0, 1)?;
        self.quad_rule(&p, n_digits, |r| {
            let one_r2 = self.sub_(&self.one(), &self.pow_(r, &self.int(2)));
            let d = self.pow_(&self.quad_at(&pd, &x, r)?, &self.int(2));
            Ok(self.div_(&self.int(2), &self.mul_(vec![one_r2, d])))
        })
    }
    fn gauss_laguerre(&self, n: i64, n_digits: i64) -> Result<Rule> {
        let x = self.dummy(Some("x"), &[], None)?;
        let p = self.quad_poly(OrthoKind::Laguerre, n, &x, &[self.zero()])?;
        let p1 = self.quad_poly(OrthoKind::Laguerre, n + 1, &x, &[self.zero()])?;
        self.quad_rule(&p, n_digits, |r| {
            let d = self.mul_(vec![
                self.pow_(&self.int(n + 1), &self.int(2)),
                self.pow_(&self.quad_at(&p1, &x, r)?, &self.int(2)),
            ]);
            Ok(self.div_(r, &d))
        })
    }
    fn gauss_hermite(&self, n: i64, n_digits: i64) -> Result<Rule> {
        let x = self.dummy(Some("x"), &[], None)?;
        let p = self.quad_poly(OrthoKind::Hermite, n, &x, &[])?;
        let p1 = self.quad_poly(OrthoKind::Hermite, n - 1, &x, &[])?;
        self.quad_rule(&p, n_digits, |r| {
            let num = self.mul_(vec![
                self.pow_(&self.int(2), &self.int(n - 1)),
                self.func_(Func::Factorial, vec![self.int(n)]),
                self.pow_(&self.special(Special::Pi), &self.half()),
            ]);
            let den = self.mul_(vec![
                self.pow_(&self.int(n), &self.int(2)),
                self.pow_(&self.quad_at(&p1, &x, r)?, &self.int(2)),
            ]);
            Ok(self.div_(&num, &den))
        })
    }
    fn gauss_gen_laguerre(&self, n: i64, alpha: &Expr, n_digits: i64) -> Result<Rule> {
        if let Node::Number(a) = alpha.node()
            && let Some(eps) = a.to_big_rational().map(|a| a + BigRational::one())
            && n > 0
            && n_digits > 0
            && eps.is_positive()
            && let Ok(digits) = u32::try_from(n_digits)
            && eps * BigInt::from(10).pow(digits) < BigRational::one()
        {
            return gen_laguerre_relative(self, n, alpha, n_digits);
        }
        gen_laguerre_standard_rule(self, n, alpha, n_digits)
    }
    fn gauss_chebyshev_t(&self, n: i64, n_digits: i64) -> Result<Rule> {
        let pi = self.special(Special::Pi);
        let (mut xi, mut w) = (vec![], vec![]);
        for i in 1..=n {
            let a = self.mul_(vec![
                self.div_(&self.sub_(&self.int(2 * i), &self.one()), &self.int(2 * n)),
                pi.clone(),
            ]);
            xi.push(self.quad_n(&self.func_(Func::Cos, vec![a]), n_digits)?);
            w.push(self.quad_n(&self.div_(&pi, &self.int(n)), n_digits)?);
        }
        Ok((xi, w))
    }
    fn gauss_chebyshev_u(&self, n: i64, n_digits: i64) -> Result<Rule> {
        let pi = self.special(Special::Pi);
        let n1 = self.add_(vec![self.int(n), self.one()]);
        let (mut xi, mut w) = (vec![], vec![]);
        for i in 1..=n {
            let a = self.mul_(vec![self.div_(&self.int(i), &n1), pi.clone()]);
            xi.push(self.quad_n(&self.func_(Func::Cos, vec![a]), n_digits)?);
            let s = self.func_(
                Func::Sin,
                vec![self.div_(&self.mul_(vec![self.int(i), pi.clone()]), &n1)],
            );
            let wi = self.mul_(vec![self.div_(&pi, &n1), self.pow_(&s, &self.int(2))]);
            w.push(self.quad_n(&wi, n_digits)?);
        }
        Ok((xi, w))
    }
    fn gauss_jacobi(&self, n: i64, alpha: &Expr, beta: &Expr, n_digits: i64) -> Result<Rule> {
        if n > 0
            && n_digits > 0
            && let (Node::Number(a), Node::Number(b)) = (alpha.node(), beta.node())
            && let (Some(a), Some(b)) = (a.to_big_rational(), b.to_big_rational())
        {
            let edge = a.min(b) + BigRational::one();
            if edge.is_positive() && edge < BigRational::new(1.into(), 10.into()) {
                return jacobi_endpoint_rule(self, n, alpha, beta, n_digits);
            }
        }
        jacobi_standard_rule(self, n, alpha, beta, n_digits)
    }
    fn gauss_lobatto(&self, n: i64, n_digits: i64) -> Result<(Rule, Expr)> {
        let x = self.dummy(Some("x"), &[], None)?;
        let p = self.quad_poly(OrthoKind::Legendre, n - 1, &x, &[])?;
        let pd = self.poly_diff(&p, 0, 1)?;
        let nn1 = self.int(n * (n - 1));
        let rule = self.quad_rule(&pd, n_digits, |r| {
            let d = self.mul_(vec![
                nn1.clone(),
                self.pow_(&self.quad_at(&p, &x, r)?, &self.int(2)),
            ]);
            Ok(self.div_(&self.int(2), &d))
        })?;
        let end = self.quad_n(&self.div_(&self.int(2), &nn1), n_digits)?;
        Ok((rule, end))
    }
}

// Away from the endpoint the absolute root tolerance is adequate.
fn gen_laguerre_standard_rule(ctx: &Context, n: i64, alpha: &Expr, n_digits: i64) -> Result<Rule> {
    let x = ctx.dummy(Some("x"), &[], None)?;
    let p = ctx.quad_poly(OrthoKind::Laguerre, n, &x, std::slice::from_ref(alpha))?;
    let p1 = ctx.quad_poly(OrthoKind::Laguerre, n - 1, &x, std::slice::from_ref(alpha))?;
    let alpha1 = ctx.add_(vec![alpha.clone(), ctx.one()]);
    let p2 = ctx.quad_poly(OrthoKind::Laguerre, n - 1, &x, &[alpha1])?;
    ctx.quad_rule(&p, n_digits, |r| {
        let num = ctx.func_(Func::Gamma, vec![ctx.add_(vec![alpha.clone(), ctx.int(n)])]);
        let den = ctx.mul_(vec![
            ctx.int(n),
            ctx.func_(Func::Gamma, vec![ctx.int(n)]),
            ctx.quad_at(&p1, &x, r)?,
            ctx.quad_at(&p2, &x, r)?,
        ]);
        Ok(ctx.div_(&num, &den))
    })
}

fn gen_laguerre_relative(ctx: &Context, n: i64, alpha: &Expr, digits: i64) -> Result<Rule> {
    let x = ctx.dummy(Some("x"), &[], None)?;
    let p = ctx.quad_poly(OrthoKind::Laguerre, n, &x, std::slice::from_ref(alpha))?;
    let derivative = ctx.poly_diff(&p, 0, 1)?;
    let guard_digits = digits
        .checked_add(8)
        .and_then(|d| u32::try_from(d).ok())
        .ok_or_else(|| Error::InvalidArgument("quadrature precision out of range".into()))?;
    let tol = BigRational::new(BigInt::one(), BigInt::from(10).pow(guard_digits));
    let order = ctx.add_(vec![ctx.int(n), ctx.one()]);
    let gamma = |a| ctx.func_(Func::Gamma, vec![a]);
    let scale = ctx.div_(
        &gamma(ctx.add_(vec![order.clone(), alpha.clone()])),
        &gamma(order),
    );
    let (mut nodes, mut weights) = (vec![], vec![]);
    for r in ctx.rootof_real_roots(&p, true)? {
        let r = if bela_polytools::rootof::is_rootof(&r) {
            let Interval::Real(mut interval) = ctx.crootof_interval(&r)? else {
                return Err(Error::Unsupported("expected a real Laguerre node".into()));
            };
            // For alpha > -1 every node is strictly positive. A positive
            // lower bound certifies the relative width. Refine a local copy:
            // do not change the shared isolating intervals.
            while !interval.a().is_positive() {
                interval = interval.refine_step(1);
            }
            let target = interval.a() * &tol;
            ctx.big_rational(&interval.refine_size(&target).center())
        } else {
            r
        };
        // At a root r, (n+alpha) L_(n-1)^alpha(r) = -r L_n'(r)
        // and L_(n-1)^(alpha+1) = -L_n'. This avoids evaluation of
        // L_(n-1)^alpha near its own small root.
        let slope = ctx.quad_at(&derivative, &x, &r)?;
        let den = ctx.mul_(vec![r.clone(), ctx.pow_(&slope, &ctx.int(2))]);
        nodes.push(ctx.quad_n(&r, digits)?);
        weights.push(ctx.quad_n(&ctx.div_(&scale, &den), digits)?);
    }
    Ok((nodes, weights))
}

fn jacobi_endpoint_rule(
    ctx: &Context,
    n: i64,
    alpha: &Expr,
    beta: &Expr,
    digits: i64,
) -> Result<Rule> {
    let x = ctx.dummy(Some("x"), &[], None)?;
    let p = ctx.quad_poly(OrthoKind::Jacobi, n, &x, &[alpha.clone(), beta.clone()])?;
    let coefs = p.rep.leaf();
    // For alpha,beta > -1 these n roots are simple and interior. Isolate
    // directly, rather than tightening the strict producer's cached CRootOfs.
    let intervals = dup_isolate_real_roots_sqf_blackbox(coefs, &p.dom, None, None, None, false)
        .map_err(poly_err)?;
    if intervals.len() as i64 != n || coefs.len() != intervals.len() + 1 {
        return Err(Error::Unsupported(
            "incomplete Jacobi root isolation".into(),
        ));
    }
    let mut derivative = Vec::with_capacity(intervals.len());
    let mut lipschitz = BigRational::zero();
    for (coeff, degree) in coefs.iter().zip((1..=n).rev()) {
        let c = match coeff {
            Coef::Int(i) => BigRational::from_integer(i.clone()),
            Coef::Rat(q) => q.clone(),
            _ => {
                return Err(Error::Unsupported(
                    "expected rational Jacobi polynomial".into(),
                ));
            }
        } * BigInt::from(degree);
        lipschitz += c.abs() * BigInt::from(degree - 1);
        derivative.push(c);
    }

    // Jacobi's positive derivative-squared weight formula. Unlike the
    // consecutive-polynomial formula, it avoids cancellation in P_(n+1).
    let sum_plus_one = ctx.add_(vec![alpha.clone(), beta.clone(), ctx.one()]);
    let gamma_shift =
        |a: &Expr| ctx.func_(Func::Gamma, vec![ctx.add_(vec![ctx.int(n), a.clone()])]);
    let scale = ctx.div_(
        &ctx.mul_(vec![
            ctx.pow_(&ctx.int(2), &sum_plus_one),
            gamma_shift(&ctx.add_(vec![alpha.clone(), ctx.one()])),
            gamma_shift(&ctx.add_(vec![beta.clone(), ctx.one()])),
        ]),
        &ctx.mul_(vec![gamma_shift(&sum_plus_one), gamma_shift(&ctx.one())]),
    );
    let bad_digits = || Error::InvalidArgument("quadrature precision out of range".into());
    let work_digits = digits
        .checked_add(i64::from(n.ilog10()) + 8)
        .ok_or_else(bad_digits)?;
    let tol = BigRational::new(
        BigInt::one(),
        BigInt::from(10).pow(u32::try_from(work_digits).map_err(|_| bad_digits())?),
    );
    let mut nodes = Vec::with_capacity(intervals.len());
    let mut weights = Vec::with_capacity(intervals.len());
    for mut interval in intervals {
        let (r, distance, slope) = loop {
            let r = interval.center();
            let distance =
                (interval.a() + BigRational::one()).min(BigRational::one() - interval.b());
            if distance.is_positive() {
                let dx = interval.dx();
                if dx <= &distance * &tol {
                    let slope = derivative
                        .iter()
                        .fold(BigRational::zero(), |v, c| v * &r + c);
                    // On [-1,1], sum |coeff(P'')| bounds the slope error
                    // per unit of root error. Both weight factors must be
                    // accurate *relatively*, even when 1-r^2 is tiny.
                    if !slope.is_zero() && &lipschitz * &dx <= slope.abs() * &tol {
                        break (r, distance, slope);
                    }
                }
            }
            if interval.dx().is_zero() {
                return Err(Error::Unsupported("degenerate Jacobi node".into()));
            }
            interval = interval.refine_step(4);
        };
        // Rounding x to `digits` would erase a small 1 ± x even with an
        // accurate root and weight. Retain enough digits for that distance.
        let extra = distance
            .denom()
            .to_str_radix(10)
            .len()
            .saturating_sub(distance.numer().to_str_radix(10).len())
            + 1;
        let node_digits = work_digits
            .checked_add(i64::try_from(extra).map_err(|_| bad_digits())?)
            .ok_or_else(bad_digits)?;
        let den = (BigRational::one() - &r * &r) * &slope * &slope;
        nodes.push(ctx.quad_n(&ctx.big_rational(&r), node_digits)?);
        weights.push(ctx.quad_n(&ctx.div_(&scale, &ctx.big_rational(&den)), digits)?);
    }
    Ok((nodes, weights))
}

// Away from the endpoints the standard weight formula is well-conditioned.
fn jacobi_standard_rule(
    ctx: &Context,
    n: i64,
    alpha: &Expr,
    beta: &Expr,
    n_digits: i64,
) -> Result<Rule> {
    let x = ctx.dummy(Some("x"), &[], None)?;
    let ab = [alpha.clone(), beta.clone()];
    let p = ctx.quad_poly(OrthoKind::Jacobi, n, &x, &ab)?;
    let pd = ctx.poly_diff(&p, 0, 1)?;
    let pn = ctx.quad_poly(OrthoKind::Jacobi, n + 1, &x, &ab)?;
    let gamma = |e: Expr| ctx.func_(Func::Gamma, vec![e]);
    let nn = ctx.int(n);
    ctx.quad_rule(&p, n_digits, |r| {
        let s = ctx.add_(vec![alpha.clone(), beta.clone()]);
        let c1 = ctx.div_(
            &ctx.neg_(&ctx.add_(vec![ctx.int(2 * n), s.clone(), ctx.int(2)])),
            &ctx.add_(vec![nn.clone(), s.clone(), ctx.one()]),
        );
        let c2 = ctx.div_(
            &ctx.mul_(vec![
                gamma(ctx.add_(vec![nn.clone(), alpha.clone(), ctx.one()])),
                gamma(ctx.add_(vec![nn.clone(), beta.clone(), ctx.one()])),
            ]),
            &ctx.mul_(vec![
                gamma(ctx.add_(vec![nn.clone(), s.clone(), ctx.one()])),
                gamma(ctx.int(n + 2)),
            ]),
        );
        let c3 = ctx.div_(
            &ctx.pow_(&ctx.int(2), &s),
            &ctx.mul_(vec![ctx.quad_at(&pd, &x, r)?, ctx.quad_at(&pn, &x, r)?]),
        );
        Ok(ctx.mul_(vec![c1, c2, c3]))
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuadratureContextInternal {
    /// `e.n(n_digits)`.
    fn quad_n(&self, e: &Expr, n_digits: i64) -> Result<Expr>;
    /// `p.subs(x, r)` of a univariate `Poly`: its value at `r`.
    fn quad_at(&self, p: &Poly, x: &Expr, r: &Expr) -> Result<Expr>;
    /// The real roots of `p`, each `CRootOf` as `eval_rational(1/10**(n_digits
    /// + 2))`.
    fn quad_roots(&self, p: &Poly, n_digits: i64) -> Result<Vec<Expr>>;
    fn quad_poly(&self, kind: OrthoKind, n: i64, x: &Expr, params: &[Expr]) -> Result<Poly>;
    /// The points (each root to `n_digits`) and the weights `weight(r)`.
    fn quad_rule(
        &self,
        p: &Poly,
        n_digits: i64,
        weight: impl Fn(&Expr) -> Result<Expr>,
    ) -> Result<Rule>;
}

impl QuadratureContextInternal for crate::Context {
    fn quad_n(&self, e: &Expr, n_digits: i64) -> Result<Expr> {
        self.evalf(e, n_digits, &crate::EvalfOptions::default())
            .map_err(|e| Error::Unsupported(format!("evalf: {e:?}")))
    }
    fn quad_at(&self, p: &Poly, x: &Expr, r: &Expr) -> Result<Expr> {
        Ok(self.expand_(&self.subs_(&self.poly_as_expr(p), x, r)?))
    }
    fn quad_roots(&self, p: &Poly, n_digits: i64) -> Result<Vec<Expr>> {
        let exp = u32::try_from(n_digits + 2)
            .map_err(|_| Error::InvalidArgument("n_digits must be nonnegative".into()))?;
        let dx = BigRational::new(BigInt::from(1), BigInt::from(10).pow(exp));
        self.rootof_real_roots(p, true)?
            .into_iter()
            .map(|r| {
                if bela_polytools::rootof::is_rootof(&r) {
                    self.crootof_eval_rational(&r, Some(dx.clone()), None, 15)
                } else {
                    Ok(r)
                }
            })
            .collect()
    }
    fn quad_poly(&self, kind: OrthoKind, n: i64, x: &Expr, params: &[Expr]) -> Result<Poly> {
        self.named_poly(kind, &self.int(n), Some(x), params)
    }
    fn quad_rule(
        &self,
        p: &Poly,
        n_digits: i64,
        weight: impl Fn(&Expr) -> Result<Expr>,
    ) -> Result<Rule> {
        let (mut xi, mut w) = (vec![], vec![]);
        for r in self.quad_roots(p, n_digits)? {
            xi.push(self.quad_n(&r, n_digits)?);
            w.push(self.quad_n(&weight(&r)?, n_digits)?);
        }
        Ok((xi, w))
    }
}

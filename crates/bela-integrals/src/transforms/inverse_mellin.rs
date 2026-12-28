//! The inverse Mellin transform (`sympy/integrals/transforms.py`):
//! `InverseMellinTransform._compute_transform` and
//! `_inverse_mellin_transform`, which reads `F` as a product of gamma
//! functions (`_rewrite_gamma`), that is, as the Mellin transform of a
//! Meijer G function.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Hints, TErr, TResult};
use crate::assume::Fact as AFact;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::has;
use crate::meijer::G;

/// The functions `InverseMellinTransform._compute_transform` accepts.
fn allowed(f: Func) -> bool {
    use Func as F;
    matches!(
        f,
        F::Exp
            | F::Gamma
            | F::Sin
            | F::Cos
            | F::Tan
            | F::Cot
            | F::Cosh
            | F::Sinh
            | F::Tanh
            | F::Coth
            | F::Factorial
            | F::RisingFactorial
    )
}

/// `InverseMellinTransform._none_sentinel` (`InverseLaplaceTransform`'s
/// for that class: another dummy).
pub fn none_sentinel(c: &Context, kind: Func) -> Expr {
    let token = if kind == Func::InverseLaplaceTransform {
        "inverse-laplace-none-sentinel"
    } else {
        "inverse-mellin-none-sentinel"
    };
    crate::meijer::dummy_(c, "None", token, &[]).expect("a dummy")
}

/// `InverseMellinTransform._c` (`InverseLaplaceTransform._c` for that
/// class: another dummy).
pub fn contour_c(c: &Context, kind: Func) -> Expr {
    let token = if kind == Func::InverseLaplaceTransform {
        "inverse-laplace-contour"
    } else {
        "inverse-mellin-contour"
    };
    crate::meijer::dummy_(c, "c", token, &[]).expect("a dummy")
}

/// A fundamental strip; `None` for an end to infer.
pub(crate) type Strip = (Option<Expr>, Option<Expr>);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsInverseMellinContextInternal {
    /// `InverseMellinTransform(F, s, x, a, b).doit(as_meijerg=True,
    /// needeval=True)`, as meijerint's `_rewrite_single` calls it.
    fn mellin_inverse(&self, f: &Expr, s: &Expr, x: &Expr, strip: &(Expr, Expr)) -> TResult<Expr>;
    /// `InverseMellinTransform._compute_transform(F, s, x, **hints)`.
    fn inverse_mellin_compute(
        &self,
        f: &Expr,
        s: &Expr,
        x: &Expr,
        strip: &Strip,
        as_meijerg: bool,
    ) -> TResult<(Expr, Expr)>;
    /// `_inverse_mellin_transform(F, s, x_, strip, as_meijerg)`, with its
    /// condition.
    fn inverse_mellin_helper(
        &self,
        f: &Expr,
        s: &Expr,
        x_: &Expr,
        strip: &Strip,
        as_meijerg: bool,
    ) -> TResult<(Expr, Expr)>;
}

impl TransformsInverseMellinContextInternal for crate::Context {
    fn mellin_inverse(&self, f: &Expr, s: &Expr, x: &Expr, strip: &(Expr, Expr)) -> TResult<Expr> {
        let hints = Hints {
            needeval: Some(true),
            as_meijerg: Some(true),
            ..Default::default()
        };
        let args = [
            f.clone(),
            s.clone(),
            x.clone(),
            strip.0.clone(),
            strip.1.clone(),
        ];
        Ok(self
            .transform_doit_(Func::InverseMellinTransform, &args, &hints)?
            .result()
            .clone())
    }
    fn inverse_mellin_compute(
        &self,
        f: &Expr,
        s: &Expr,
        x: &Expr,
        strip: &Strip,
        as_meijerg: bool,
    ) -> TResult<(Expr, Expr)> {
        for n in crate::traverse::post_order(std::slice::from_ref(f)) {
            let unrecognised = match n.node() {
                Node::Func(fun, _) => !allowed(*fun),
                Node::Apply(..) => true,
                _ => false,
            };
            if unrecognised && has(&n, s) {
                return Err(TErr::Transform(
                    "Inverse Mellin",
                    format!("Component {n} not recognised."),
                ));
            }
        }
        self.inverse_mellin_helper(f, s, x, strip, as_meijerg)
    }
    fn inverse_mellin_helper(
        &self,
        f: &Expr,
        s: &Expr,
        x_: &Expr,
        strip: &Strip,
        as_meijerg: bool,
    ) -> TResult<(Expr, Expr)> {
        let x = crate::meijer::dummy(
            self,
            "t",
            "inverse-mellin-transform",
            f,
            &[(AFact::Positive, true)],
        )?;
        let f = self.rewrite(f, crate::rewrite::Target::Gamma { piecewise: true })?;
        let candidates = [
            self.factor(&f, &[])?,
            self.expand_mul_(&f),
            self.expand(&f)?,
        ];
        for g in candidates {
            if matches!(g.node(), Node::Add(_)) {
                let mut ress = vec![];
                let mut conds = vec![];
                let terms = crate::order::sympy_args(&g);
                let strip = &common_strip(self, &terms, s, strip)?;
                for term in terms.iter() {
                    let (r, c) = self.inverse_mellin_helper(term, s, &x, strip, as_meijerg)?;
                    ress.push(r);
                    conds.push(c);
                }
                let mut res = self.add_(ress);
                if !as_meijerg {
                    let mut gens: Vec<Expr> =
                        crate::traverse::post_order(std::slice::from_ref(&res))
                            .into_iter()
                            .filter(|n| matches!(n.node(), Node::Func(Func::Heaviside, _)))
                            .collect();
                    gens.sort_by_cached_key(crate::order::sort_key);
                    gens.dedup();
                    res = self.factor(&res, &gens)?;
                }
                return Ok((self.subs(&res, &x, x_)?, self.and_or(true, conds)?));
            }
            let form = match self.mellin_rewrite_gamma(&g, s, strip.0.as_ref(), strip.1.as_ref()) {
                Ok(form) => form,
                Err(TErr::Transform(..)) => continue,
                Err(e) => return Err(e),
            };
            let argument = self.div_(&form.argument, &self.pow_(&x, &form.exponent));
            let gexpr =
                match self.meijerg_new(&form.an, &form.ap, &form.bm, &form.bq, &argument, true) {
                    Ok(g) => g,
                    Err(Error::InvalidArgument(_)) => continue,
                    Err(e) => return Err(e.into()),
                };
            let Some(gg) = G::from_expr(&gexpr) else {
                return Err(TErr::Err(Error::Unsupported(
                    "inverse Mellin: G evaluated".into(),
                )));
            };
            let h = if as_meijerg {
                gexpr.clone()
            } else {
                let h = match self.hyperexpand(&gexpr) {
                    Ok(h) => h,
                    Err(Error::NotImplemented(_)) => {
                        return Err(TErr::Transform(
                            "Inverse Mellin",
                            "Could not calculate integral".into(),
                        ));
                    }
                    Err(e) => return Err(e.into()),
                };
                match h.node() {
                    Node::Func(Func::Piecewise, p) if p.len() == 3 => {
                        let piece = |i: usize| match p[i].node() {
                            Node::Compound(Compound::ExprCondPair, v) => v[0].clone(),
                            _ => p[i].clone(),
                        };
                        let abs_c = self.func(Func::Abs, std::slice::from_ref(&form.argument))?;
                        let half = self.half();
                        let h1 =
                            self.func(Func::Heaviside, &[self.sub_(&x, &abs_c), half.clone()])?;
                        let h2 = self.func(Func::Heaviside, &[self.sub_(&abs_c, &x), half])?;
                        self.add_(vec![
                            self.mul_(vec![h1, piece(0)]),
                            self.mul_(vec![h2, piece(1)]),
                        ])
                    }
                    _ => h,
                }
            };
            // cond = [Abs(arg(G.argument)) < G.delta*pi]
            let pi = self.special(Special::Pi);
            let delta = self.mj_rat(gg.delta2(), 2);
            let angle = self.func(
                Func::Abs,
                &[self.func(Func::Arg, std::slice::from_ref(&gg.argument))?],
            )?;
            let bound = self.mul_(vec![delta, pi]);
            let c1 = self.relational(Compound::StrictLessThan, &angle, &bound)?;
            let lens = gg.ap.len() + gg.an.len() != gg.bm.len() + gg.bq.len();
            let nu = self.func(Func::Re, &[gg.nu(self)])?;
            let c2 = if lens {
                self.special(Special::True)
            } else {
                self.relational(
                    Compound::GreaterThan,
                    &self.zero(),
                    &self.add_(vec![nu, self.one()]),
                )?
            };
            let c3 = self.relational(Compound::Equality, &angle, &bound)?;
            let cond = self.and_or(false, vec![c1, self.and_or(true, vec![c2, c3])?])?;
            if matches!(cond.node(), Node::Special(Special::False)) {
                return Err(TErr::Transform(
                    "Inverse Mellin",
                    "does not converge".into(),
                ));
            }
            return Ok((self.subs(&self.mul_(vec![h, form.fac]), &x, x_)?, cond));
        }
        Err(TErr::Transform("Inverse Mellin", String::new()))
    }
}

/// The part of `strip` left of every pole that one of the `terms` has inside
/// of it. The sum has none there, so any line in the strip will do for it, but
/// it has to be the same line for all terms: `gamma(s)*gamma(1 - s)` and
/// `gamma(s - 1)*gamma(2 - s)` add up to zero, and have no line in common on
/// which the poles of each function are on the usual side.
fn common_strip(c: &Context, terms: &[Expr], s: &Expr, strip: &Strip) -> TResult<Strip> {
    let (Some(from), Some(to)) = strip else {
        return Ok(strip.clone());
    };
    let mut to = to.clone();
    let before = |a: &Expr, b: &Expr| -> TResult<bool> {
        let r = c.relational(Compound::StrictLessThan, a, b)?;
        Ok(matches!(r.node(), Node::Special(Special::True)))
    };
    for n in crate::traverse::post_order(terms) {
        let (argument, poles) = match n.node() {
            Node::Func(Func::Gamma, args) => (&args[0], POLES),
            Node::Pow([base, power]) if crate::assume::facts(power).negative() == Some(true) => {
                (base, 1)
            }
            _ => continue,
        };
        if !has(argument, s) {
            continue;
        }
        let slope = c.diff1(argument, s)?;
        if has(&slope, s) || slope.is_zero() {
            continue;
        }
        let there = c.subs(argument, s, &c.zero())?;
        for k in 0..poles {
            let pole = c.neg_(&c.div_(&c.add2_(&there, &c.int(k)), &slope));
            if before(from, &pole)? && before(&pole, &to)? {
                to = pole;
            }
        }
    }
    Ok((Some(from.clone()), Some(to)))
}

/// How many poles of a gamma function are looked at.
const POLES: i64 = 16;

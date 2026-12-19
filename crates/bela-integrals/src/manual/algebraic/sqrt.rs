//! `sqrt_linear_rule` (substitute a common `(a+b*x)**(1/n)`) and
//! `sqrt_quadratic_rule` (a polynomial times an odd power of the square
//! root of a quadratic).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::number::{Integer, Number};

use super::super::rules::{Kind, Rule};
use super::super::shape::{polynomial_candidate, quadratic_radical_candidate};
use super::super::steps::Step;
use super::super::util::{IsOddInteger, find, int_value, is_true};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualAlgebraicSqrtContextInternal {
    /// `sqrt_linear_rule`: substitute a common `(a+b*x)**(1/n)`.
    fn sqrt_linear_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `sqrt_quadratic_rule(integral, degenerate)`.
    fn sqrt_quadratic_rule(&self, integrand: &Expr, x: &Expr, degenerate: bool) -> Result<Step>;
    /// `sqrt_quadratic_denom_rule(numer_poly, integrand)` of
    /// `sqrt_quadratic_rule`.
    fn sqrt_quadratic_denom_rule(
        &self,
        numer_poly: &bela_polytools::poly::Poly,
        integrand: &Expr,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        x: &Expr,
    ) -> Result<Rule>;
}

impl ManualAlgebraicSqrtContextInternal for crate::Context {
    fn sqrt_linear_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let mut pattern = None;
        let (mut a0, mut b0) = (self.zero(), self.zero());
        let (mut bases, mut qs, mut bs): (Vec<Expr>, Vec<Integer>, Vec<Expr>) =
            (vec![], vec![], vec![]);
        for pw in find(integrand, |e| matches!(e.node(), Node::Pow(_))) {
            let (base, ex) = (pw.args()[0].clone(), pw.args()[1].clone());
            // skip 1/x and sqrt(2)
            if int_value(&ex).is_some() || !self.mfs(&base, x) {
                continue;
            }
            // exclude x**pi
            let q = match ex.as_number() {
                Some(Number::Rational(r)) => r.denom().clone(),
                _ => return Ok(None),
            };
            if !polynomial_candidate(&base, x, 1) {
                continue;
            }
            if pattern.is_none() {
                let wa = self.mwild("a", std::slice::from_ref(x))?;
                let wb = self.mwild("b", &[x.clone(), self.zero()])?;
                let pat = self.add_(vec![wa.clone(), self.mul_(vec![wb.clone(), x.clone()])]);
                pattern = Some((wa, wb, pat));
            }
            let (wa, wb, pat) = pattern.as_ref().unwrap();
            let Some(m) = self.pattern_match(&base, pat, false)? else {
                continue;
            };
            if m.0.is_empty() {
                continue;
            }
            let (a1, b1) = (self.mreq(&m, wa)?, self.mreq(&m, wb)?);
            // cannot transform sqrt(x) to sqrt(x+1) or sqrt(-x)
            if self.mul_(vec![a0.clone(), b1.clone()]) != self.mul_(vec![a1.clone(), b0.clone()])
                || ask(&self.div_(&b0, &b1), Fact::Nonnegative) != Some(true)
            {
                return Ok(None);
            }
            // choose the latter of sqrt(2*x) and sqrt(x) as representative
            if b0.is_zero() || is_true(&self.mgt(&self.div_(&b0, &b1), &self.one())?) {
                (a0, b0) = (a1, b1.clone());
            }
            bases.push(base);
            bs.push(b1);
            qs.push(q);
        }
        if b0.is_zero() {
            return Ok(None);
        }
        let mut q0 = Integer::ONE;
        for q in &qs {
            q0 = Integer::from_big(num_integer::Integer::lcm(&q0.to_big(), &q.to_big()));
        }
        let q0e = self.number(Number::Integer(q0.clone()));
        let u_x = self.pow_(
            &self.add_(vec![a0.clone(), self.mul_(vec![b0.clone(), x.clone()])]),
            &self.div_(&self.one(), &q0e),
        );
        let u = self.dummy(Some("u"), &[], None)?;
        let mut d: Vec<(Expr, Expr)> = vec![];
        for ((base, b), q) in bases.iter().zip(&bs).zip(&qs) {
            let qe = self.number(Number::Integer(q.clone()));
            let inv = self.div_(&self.one(), &qe);
            let k = self.pow_(base, &inv);
            let v = self.mul_(vec![
                self.pow_(&self.div_(b, &b0), &inv),
                self.pow_(&u, &self.div_(&q0e, &qe)),
            ]);
            match d.iter_mut().find(|(o, _)| *o == k) {
                Some(p) => p.1 = v,
                None => d.push((k, v)),
            }
        }
        let substituted = self.subs_dict(integrand, &d)?;
        let back = self.div_(&self.sub_(&self.pow_(&u, &q0e), &a0), &b0);
        let substituted = self.msubs(&substituted, x, &back)?;
        let new = self.div_(
            &self.mul_(vec![
                substituted,
                self.pow_(&u, &self.sub_(&q0e, &self.one())),
                q0e.clone(),
            ]),
            &b0,
        );
        let substep = self.integral_steps(&new, &u)?;
        if substep.contains_dont_know() {
            return Ok(None);
        }
        let mut step = Rule::new(
            integrand,
            x,
            Kind::U {
                u_var: u,
                u_func: u_x,
                substep: Box::new(substep),
            },
        );
        let generic_cond = self.mne(&b0, &self.zero())?;
        if !is_true(&generic_cond) {
            let zs: Vec<(Expr, Expr)> = {
                let mut v: Vec<(Expr, Expr)> = vec![];
                for b in &bs {
                    if !v.iter().any(|(o, _)| o == b) {
                        v.push((b.clone(), self.zero()));
                    }
                }
                v
            };
            let simplified = self.subs_dict(integrand, &zs)?;
            let degenerate = self.integral_steps(&simplified, x)?;
            step = Rule::new(
                integrand,
                x,
                Kind::Piecewise {
                    subfunctions: vec![(step, generic_cond), (degenerate, self.strue())],
                },
            );
        }
        Ok(Some(step))
    }
    fn sqrt_quadratic_rule(&self, integrand: &Expr, x: &Expr, degenerate: bool) -> Result<Step> {
        if !quadratic_radical_candidate(integrand, x) {
            return Ok(None);
        }
        let int = |k: i64| self.int(k);
        let xs = std::slice::from_ref(x);
        let wa = self.mwild("a", xs)?;
        let wb = self.mwild("b", xs)?;
        let wc = self.mwild("c", &[x.clone(), self.zero()])?;
        let wf = self.mwild("f", &[])?;
        let wn = self.mwild_p("n", &[], Arc::new(IsOddInteger))?;
        let quad = |a: &Expr, b: &Expr, c: &Expr| {
            self.add_(vec![
                a.clone(),
                self.mul_(vec![b.clone(), x.clone()]),
                self.mul_(vec![c.clone(), self.pow_(x, &int(2))]),
            ])
        };
        let pat = self.mul_(vec![
            wf.clone(),
            self.pow_(&self.msqrt(&quad(&wa, &wb, &wc)), &wn),
        ]);
        let Some(m) = self.pattern_match(integrand, &pat, false)? else {
            return Ok(None);
        };
        if m.0.is_empty() {
            return Ok(None);
        }
        let a = self.mreq(&m, &wa)?;
        let b = self.mreq(&m, &wb)?;
        let c = self.mreq(&m, &wc)?;
        let f = self.mreq(&m, &wf)?;
        let n = self.mreq(&m, &wn)?;
        let Some(f_poly) = self.as_poly_opt(&f, xs)? else {
            return Ok(None);
        };
        let generic_cond = self.mne(&c, &self.zero())?;
        let degenerate_step = if !degenerate || is_true(&generic_cond) {
            None
        } else if ask(&b, Fact::Zero) == Some(true) {
            Some(self.integral_steps(
                &self.mul_(vec![f.clone(), self.pow_(&self.msqrt(&a), &n)]),
                x,
            )?)
        } else {
            let lin = self.add_(vec![a.clone(), self.mul_(vec![b.clone(), x.clone()])]);
            self.sqrt_linear_rule(
                &self.mul_(vec![f.clone(), self.pow_(&self.msqrt(&lin), &n)]),
                x,
            )?
        };
        let q = quad(&a, &b, &c);
        let nv = int_value(&n).and_then(|k| k.to_i64()).unwrap_or(0);
        let generic_step = if nv > 0 {
            // rewrite poly * sqrt(s)**(2*k-1) to poly*s**k / sqrt(s)
            let k = (nv + 1) / 2;
            let qk = self
                .as_poly_opt(&self.pow_(&q, &int(k)), xs)?
                .ok_or_else(|| Error::Polynomial("sqrt_quadratic_rule".into()))?;
            let numer_poly = self.poly_mul2(&f_poly, &qk)?;
            let rewritten = self.div_(&self.poly_as_expr(&numer_poly), &self.msqrt(&q));
            let substep = self.sqrt_quadratic_denom_rule(&numer_poly, &rewritten, &a, &b, &c, x)?;
            Rule::new(
                integrand,
                x,
                Kind::Rewrite {
                    rewritten,
                    substep: Box::new(substep),
                },
            )
        } else if nv == -1 {
            self.sqrt_quadratic_denom_rule(&f_poly, integrand, &a, &b, &c, x)?
        } else {
            return Ok(None); // todo: handle n < -1 case
        };
        self.add_degenerate_step(&generic_cond, generic_step, degenerate_step)
            .map(Some)
    }
    fn sqrt_quadratic_denom_rule(
        &self,
        numer_poly: &bela_polytools::poly::Poly,
        integrand: &Expr,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        x: &Expr,
    ) -> Result<Rule> {
        let int = |k: i64| self.int(k);
        let one = self.one();
        let q = self.add_(vec![
            a.clone(),
            self.mul_(vec![b.clone(), x.clone()]),
            self.mul_(vec![c.clone(), self.pow_(x, &int(2))]),
        ]);
        let denom = self.msqrt(&q);
        let deg = self.poly_degree(numer_poly, 0);
        if deg.is_none_or(|d| d <= 1) {
            // integrand == (d+e*x)/sqrt(a+b*x+c*x**2)
            let (e, d) = if deg == Some(1) {
                let cs = self.poly_all_coeffs(numer_poly)?;
                (cs[0].clone(), cs[1].clone())
            } else {
                (self.zero(), self.poly_as_expr(numer_poly))
            };
            // rewrite numerator to A*(2*c*x+b) + B
            let big_a = self.div_(&e, &self.mul_(vec![int(2), c.clone()]));
            let big_b = self.sub_(&d, &self.mul_(vec![big_a.clone(), b.clone()]));
            let pre_substitute = self.div_(
                &self.add_(vec![
                    self.mul_(vec![self.mul_(vec![int(2), c.clone()]), x.clone()]),
                    b.clone(),
                ]),
                &denom,
            );
            let mut linear_step = None;
            let mut constant_step = None;
            if !big_a.is_zero() {
                let u = self.dummy(Some("u"), &[], None)?;
                let pow_rule = Rule::new(
                    &self.div_(&one, &self.msqrt(&u)),
                    &u,
                    Kind::Power {
                        base: u.clone(),
                        exp: self.neg_(&self.mhalf()),
                    },
                );
                let mut ls = Rule::new(
                    &pre_substitute,
                    x,
                    Kind::U {
                        u_var: u,
                        u_func: q.clone(),
                        substep: Box::new(pow_rule),
                    },
                );
                if big_a != one {
                    ls = Rule::new(
                        &self.mul_(vec![big_a.clone(), pre_substitute.clone()]),
                        x,
                        Kind::ConstantTimes {
                            constant: big_a.clone(),
                            other: pre_substitute.clone(),
                            substep: Box::new(ls),
                        },
                    );
                }
                linear_step = Some(ls);
            }
            if !big_b.is_zero() {
                let inv = self.div_(&one, &denom);
                let cs = self.inverse_trig_rule(&inv, x, false)?;
                constant_step = match cs {
                    Some(cs) if big_b != one => Some(Rule::new(
                        &self.div_(&big_b, &denom),
                        x,
                        Kind::ConstantTimes {
                            constant: big_b.clone(),
                            other: inv,
                            substep: Box::new(cs),
                        },
                    )),
                    other => other,
                };
            }
            return match (linear_step, constant_step) {
                (Some(ls), Some(cs)) => {
                    let add = self.add_unevaluated(vec![
                        self.mul_(vec![big_a, pre_substitute]),
                        self.div_(&big_b, &denom),
                    ])?;
                    Ok(Rule::new(
                        integrand,
                        x,
                        Kind::Rewrite {
                            rewritten: add.clone(),
                            substep: Box::new(Rule::new(
                                &add,
                                x,
                                Kind::Add {
                                    substeps: vec![ls, cs],
                                },
                            )),
                        },
                    ))
                }
                (Some(s), None) | (None, Some(s)) => Ok(s),
                (None, None) => Err(Error::Attribute(
                    "'NoneType' object has no attribute 'integrand'".into(),
                )),
            };
        }
        let coeffs = self.poly_all_coeffs(numer_poly)?;
        Ok(Rule::new(
            integrand,
            x,
            Kind::SqrtQuadraticDenom {
                a: a.clone(),
                b: b.clone(),
                c: c.clone(),
                coeffs,
            },
        ))
    }
}

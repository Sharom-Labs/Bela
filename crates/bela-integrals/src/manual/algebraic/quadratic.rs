//! `inverse_trig_rule` (`1/sqrt` of a quadratic: `asin`, `asinh`, `log`)
//! and `quadratic_denom_rule` (a linear function over a quadratic).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::Expr;

use super::super::rules::{Kind, Rule};
use super::super::shape::{polynomial_candidate, quadratic_reciprocal_candidate};
use super::super::steps::Step;
use super::super::util::{is_false, is_true, mget};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualAlgebraicQuadraticContextInternal {
    /// `make_inverse_trig` of `inverse_trig_rule`.
    #[allow(clippy::too_many_arguments)]
    fn make_inverse_trig(
        &self,
        integrand: &Expr,
        x: &Expr,
        arcsinh: bool,
        a: &Expr,
        sign_a: i64,
        c: &Expr,
        sign_c: i64,
        h: &Expr,
    ) -> Result<Rule>;
    /// `inverse_trig_rule(integral, degenerate)`.
    fn inverse_trig_rule(&self, integrand: &Expr, x: &Expr, degenerate: bool) -> Result<Step>;
    /// `quadratic_denom_rule`.
    fn quadratic_denom_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
}

impl ManualAlgebraicQuadraticContextInternal for crate::Context {
    #[allow(clippy::too_many_arguments)]
    fn make_inverse_trig(
        &self,
        integrand: &Expr,
        x: &Expr,
        arcsinh: bool,
        a: &Expr,
        sign_a: i64,
        c: &Expr,
        sign_c: i64,
        h: &Expr,
    ) -> Result<Rule> {
        let u_var = self.dummy(Some("u"), &[], None)?;
        let one = self.one();
        let int = |k: i64| self.int(k);
        let xh = self.sub_(x, h);
        let rewritten = self.div_(
            &one,
            &self.msqrt(&self.add_(vec![
                self.mul_(vec![int(sign_a), a.clone()]),
                self.mul_(vec![
                    self.mul_(vec![int(sign_c), c.clone()]),
                    self.pow_(&xh, &int(2)),
                ]),
            ])),
        );
        let mut quadratic_base = self.mul_(vec![self.msqrt(&self.div_(c, a)), xh]);
        let constant = self.div_(&one, &self.msqrt(c));
        let mut u_func = None;
        if quadratic_base != *x {
            u_func = Some(quadratic_base);
            quadratic_base = u_var.clone();
        }
        let standard_form = self.div_(
            &one,
            &self.msqrt(&self.add_(vec![
                int(sign_a),
                self.mul_(vec![int(sign_c), self.pow_(&quadratic_base, &int(2))]),
            ])),
        );
        let kind = if arcsinh { Kind::Arcsinh } else { Kind::Arcsin };
        let mut substep = Rule::new(&standard_form, &quadratic_base, kind);
        if constant != one {
            substep = Rule::new(
                &self.mul_(vec![constant.clone(), standard_form.clone()]),
                x,
                Kind::ConstantTimes {
                    constant,
                    other: standard_form,
                    substep: Box::new(substep),
                },
            );
        }
        if let Some(u_func) = u_func {
            substep = Rule::new(
                &rewritten,
                x,
                Kind::U {
                    u_var,
                    u_func,
                    substep: Box::new(substep),
                },
            );
        }
        if !h.is_zero() {
            substep = Rule::new(
                integrand,
                x,
                Kind::CompleteSquare {
                    rewritten,
                    substep: Box::new(substep),
                },
            );
        }
        Ok(substep)
    }
    fn inverse_trig_rule(&self, integrand: &Expr, x: &Expr, degenerate: bool) -> Result<Step> {
        let int = |k: i64| self.int(k);
        let (base, ex) = self.as_base_exp(integrand);
        if !polynomial_candidate(&base, x, 2) {
            return Ok(None);
        }
        let xs = std::slice::from_ref(x);
        let wa = self.mwild("a", xs)?;
        let wb = self.mwild("b", xs)?;
        let wc = self.mwild("c", &[x.clone(), self.zero()])?;
        let pat = self.add_(vec![
            wa.clone(),
            self.mul_(vec![wb.clone(), x.clone()]),
            self.mul_(vec![wc.clone(), self.pow_(x, &int(2))]),
        ]);
        let Some(m) = self.pattern_match(&base, &pat, false)? else {
            return Ok(None);
        };
        if m.0.is_empty() {
            return Ok(None);
        }
        let z = || self.zero();
        let a = mget(&m, &wa).unwrap_or_else(z);
        let b = mget(&m, &wb).unwrap_or_else(z);
        let c = mget(&m, &wc).unwrap_or_else(z);
        let generic_cond = self.mne(&c, &z())?;
        let degenerate_step = if !degenerate || is_true(&generic_cond) {
            None
        } else if ask(&b, Fact::Zero) == Some(true) {
            Some(Rule::new(&self.pow_(&a, &ex), x, Kind::Constant))
        } else {
            let lin = self.pow_(
                &self.add_(vec![a.clone(), self.mul_(vec![b.clone(), x.clone()])]),
                &ex,
            );
            self.sqrt_linear_rule(&lin, x)?
        };
        let two_e1 = self.add_(vec![self.mul_(vec![int(2), ex.clone()]), int(1)]);
        if self.msimplify(&two_e1)?.is_zero() {
            // rewrite base to k + c*(symbol-h)**2
            // h = -b/(2*c): Python evaluates -b first (distributing over a sum)
            let h = self.div_(&self.neg_(&b), &self.mul_(vec![int(2), c.clone()]));
            let k = self.sub_(
                &a,
                &self.div_(&self.pow_(&b, &int(2)), &self.mul_(vec![int(4), c.clone()])),
            );
            let non_square_cond = self.mne(&k, &z())?;
            let xh = self.sub_(x, &h);
            let square_step = if is_true(&non_square_cond) {
                None
            } else {
                Some(Rule::new(
                    &self.div_(
                        &self.one(),
                        &self.msqrt(&self.mul_(vec![c.clone(), self.pow_(&xh, &int(2))])),
                    ),
                    x,
                    Kind::NestedPow {
                        base: xh.clone(),
                        exp: int(-1),
                    },
                ))
            };
            if is_false(&non_square_cond) {
                return Ok(square_step);
            }
            let generic_step = Rule::new(
                integrand,
                x,
                Kind::ReciprocalSqrtQuadratic {
                    a: a.clone(),
                    b: b.clone(),
                    c: c.clone(),
                },
            );
            let mut step =
                self.add_degenerate_step(&non_square_cond, generic_step.clone(), square_step)?;
            if ask(&k, Fact::Real) == Some(true) && ask(&c, Fact::Real) == Some(true) {
                let mut rules = vec![];
                let cases = [
                    // don't apply ArccoshRule to x**2-1
                    (
                        false,
                        self.neg_(&c),
                        -1,
                        self.mand(vec![self.mgt(&k, &z())?, self.mlt(&c, &z())?])?,
                    ),
                    (
                        true,
                        c.clone(),
                        1,
                        self.mand(vec![self.mgt(&k, &z())?, self.mgt(&c, &z())?])?,
                    ),
                ];
                for (arcsinh, cc, sign_c, cond) in cases {
                    if is_true(&cond) {
                        return self
                            .make_inverse_trig(integrand, x, arcsinh, &k, 1, &cc, sign_c, &h)
                            .map(Some);
                    }
                    if !is_false(&cond) {
                        let r =
                            self.make_inverse_trig(integrand, x, arcsinh, &k, 1, &cc, sign_c, &h)?;
                        rules.push((r, cond));
                    }
                }
                if !rules.is_empty() {
                    // conditions are not thorough, need fall back rule
                    if ask(&k, Fact::Positive) != Some(true) {
                        rules.push((generic_step, self.strue()));
                    }
                    step = Rule::new(
                        integrand,
                        x,
                        Kind::Piecewise {
                            subfunctions: rules,
                        },
                    );
                } else {
                    step = generic_step;
                }
            }
            return self
                .add_degenerate_step(&generic_cond, step, degenerate_step)
                .map(Some);
        }
        if ex == self.mhalf() {
            let step = Rule::new(integrand, x, Kind::SqrtQuadratic { a, b, c });
            return self
                .add_degenerate_step(&generic_cond, step, degenerate_step)
                .map(Some);
        }
        Ok(None)
    }
    fn quadratic_denom_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        if !quadratic_reciprocal_candidate(integrand, x) {
            return Ok(None);
        }
        let int = |k: i64| self.int(k);
        let one = self.one();
        let xs = std::slice::from_ref(x);
        let (wa, wb, wc) = (
            self.mwild("a", xs)?,
            self.mwild("b", xs)?,
            self.mwild("c", xs)?,
        );
        let x2 = self.pow_(x, &int(2));
        let pat1 = self.div_(
            &wa,
            &self.add_(vec![self.mul_(vec![wb.clone(), x2.clone()]), wc.clone()]),
        );
        if let Some(m) = self.pattern_match(integrand, &pat1, false)?
            && !m.0.is_empty()
        {
            let (a, b, c) = (
                self.mreq(&m, &wa)?,
                self.mreq(&m, &wb)?,
                self.mreq(&m, &wc)?,
            );
            let general_rule = Rule::new(
                integrand,
                x,
                Kind::Arctan {
                    a: a.clone(),
                    b: b.clone(),
                    c: c.clone(),
                },
            );
            if ask(&b, Fact::ExtendedReal) == Some(true)
                && ask(&c, Fact::ExtendedReal) == Some(true)
            {
                let positive_cond = self.mgt(&self.div_(&c, &b), &self.zero())?;
                if is_true(&positive_cond) {
                    return Ok(Some(general_rule));
                }
                let coeff = self.div_(
                    &a,
                    &self.mul_(vec![int(2), self.msqrt(&self.neg_(&c)), self.msqrt(&b)]),
                );
                let constant = self.msqrt(&self.neg_(&self.div_(&c, &b)));
                let xm = self.sub_(x, &constant);
                let xp = self.add_(vec![x.clone(), constant.clone()]);
                let r1 = self.div_(&one, &xm);
                let r2 = self.div_(&one, &xp);
                let log_steps = vec![
                    Rule::new(&r1, x, Kind::Reciprocal { base: xm }),
                    Rule::new(
                        &self.neg_(&r2),
                        x,
                        Kind::ConstantTimes {
                            constant: int(-1),
                            other: r2.clone(),
                            substep: Box::new(Rule::new(&r2, x, Kind::Reciprocal { base: xp })),
                        },
                    ),
                ];
                let sub = self.sub_(&r1, &r2);
                let mut rewritten = sub.clone();
                let mut negative_step = Rule::new(
                    &sub,
                    x,
                    Kind::Add {
                        substeps: log_steps,
                    },
                );
                if coeff != one {
                    rewritten = self.mul_unevaluated(vec![coeff.clone(), sub.clone()])?;
                    negative_step = Rule::new(
                        &rewritten,
                        x,
                        Kind::ConstantTimes {
                            constant: coeff,
                            other: sub,
                            substep: Box::new(negative_step),
                        },
                    );
                }
                let negative_step = Rule::new(
                    integrand,
                    x,
                    Kind::Rewrite {
                        rewritten,
                        substep: Box::new(negative_step),
                    },
                );
                if is_false(&positive_cond) {
                    return Ok(Some(negative_step));
                }
                return Ok(Some(Rule::new(
                    integrand,
                    x,
                    Kind::Piecewise {
                        subfunctions: vec![
                            (general_rule, positive_cond),
                            (negative_step, self.strue()),
                        ],
                    },
                )));
            }
            let mut power = Rule::new(
                integrand,
                x,
                Kind::Power {
                    base: x.clone(),
                    exp: int(-2),
                },
            );
            if b != one {
                power = Rule::new(
                    integrand,
                    x,
                    Kind::ConstantTimes {
                        constant: self.div_(&one, &b),
                        other: self.pow_(x, &int(-2)),
                        substep: Box::new(power),
                    },
                );
            }
            return Ok(Some(Rule::new(
                integrand,
                x,
                Kind::Piecewise {
                    subfunctions: vec![
                        (general_rule, self.mne(&c, &self.zero())?),
                        (power, self.strue()),
                    ],
                },
            )));
        }
        let wd = self.mwild("d", xs)?;
        let pat2 = self.div_(
            &wa,
            &self.add_(vec![
                self.mul_(vec![wb.clone(), x2.clone()]),
                self.mul_(vec![wc.clone(), x.clone()]),
                wd.clone(),
            ]),
        );
        if let Some(m) = self.pattern_match(integrand, &pat2, false)?
            && !m.0.is_empty()
        {
            let (b, c) = (self.mreq(&m, &wb)?, self.mreq(&m, &wc)?);
            if ask(&b, Fact::Zero) == Some(true) {
                return Ok(None);
            }
            let u = self.dummy(Some("u"), &[], None)?;
            let shift = self.div_(&c, &self.mul_(vec![int(2), b.clone()]));
            let u_func = self.add_(vec![x.clone(), shift.clone()]);
            let twice = self.mul_(vec![int(2), b.clone(), shift.clone()]);
            let integrand2 = if self.expand(&self.sub_(&twice, &c))?.is_zero() {
                self.msubs(integrand, x, &self.sub_(&u, &shift))?
            } else {
                // The linear term cancels, but expanding doesn't show it where
                // `b` is a sum: the square would be completed again and again.
                let (a, d) = (self.mreq(&m, &wa)?, self.mreq(&m, &wd)?);
                let square = self.mul_(vec![b.clone(), self.pow_(&u, &int(2))]);
                let rest = self.sub_(&d, &self.mul_(vec![b.clone(), self.pow_(&shift, &int(2))]));
                self.div_(&a, &self.add_(vec![square, rest]))
            };
            let next = self.integral_steps(&integrand2, &u)?;
            return Ok(Some(Rule::new(
                &integrand2,
                x,
                Kind::U {
                    u_var: u,
                    u_func,
                    substep: Box::new(next),
                },
            )));
        }
        let we = self.mwild("e", xs)?;
        let pat3 = self.div_(
            &self.add_(vec![self.mul_(vec![wa.clone(), x.clone()]), wb.clone()]),
            &self.add_(vec![
                self.mul_(vec![wc.clone(), x2.clone()]),
                self.mul_(vec![wd.clone(), x.clone()]),
                we.clone(),
            ]),
        );
        if let Some(m) = self.pattern_match(integrand, &pat3, false)?
            && !m.0.is_empty()
        {
            let a = self.mreq(&m, &wa)?;
            let b = self.mreq(&m, &wb)?;
            let c = self.mreq(&m, &wc)?;
            let d = self.mreq(&m, &wd)?;
            let e = self.mreq(&m, &we)?;
            if ask(&c, Fact::Zero) == Some(true) {
                return Ok(None);
            }
            let denominator = self.add_(vec![
                self.mul_(vec![c.clone(), x2.clone()]),
                self.mul_(vec![d.clone(), x.clone()]),
                e,
            ]);
            let konst = self.div_(&a, &self.mul_(vec![int(2), c.clone()]));
            let numer1 = self.add_(vec![
                self.mul_(vec![self.mul_(vec![int(2), c]), x.clone()]),
                d.clone(),
            ]);
            let numer2 = self.add_(vec![self.neg_(&self.mul_(vec![konst.clone(), d])), b]);
            let u = self.dummy(Some("u"), &[], None)?;
            let inner = self.integral_steps(&self.pow_(&u, &int(-1)), &u)?;
            let mut step1 = Rule::new(
                integrand,
                x,
                Kind::U {
                    u_var: u,
                    u_func: denominator.clone(),
                    substep: Box::new(inner),
                },
            );
            let n1d = self.div_(&numer1, &denominator);
            if konst != one {
                step1 = Rule::new(
                    &self.div_(
                        &self.mul_(vec![konst.clone(), numer1.clone()]),
                        &denominator,
                    ),
                    x,
                    Kind::ConstantTimes {
                        constant: konst.clone(),
                        other: n1d.clone(),
                        substep: Box::new(step1),
                    },
                );
            }
            if ask(&numer2, Fact::Zero) == Some(true) {
                return Ok(Some(step1));
            }
            let n2d = self.div_(&numer2, &denominator);
            let step2 = self.integral_steps(&n2d, x)?;
            let substeps = Rule::new(
                integrand,
                x,
                Kind::Add {
                    substeps: vec![step1, step2],
                },
            );
            let rewritten = self.add_(vec![
                self.div_(&self.mul_(vec![konst, numer1]), &denominator),
                n2d,
            ]);
            return Ok(Some(Rule::new(
                integrand,
                x,
                Kind::Rewrite {
                    rewritten,
                    substep: Box::new(substeps),
                },
            )));
        }
        Ok(None)
    }
}

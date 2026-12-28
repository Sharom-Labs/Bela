//! The trigonometric and hyperbolic rules of `manualintegrate`:
//! `trig_rule`, `trig_product_rule`, `hyperbolic_rule`, the powers and
//! products (`sin**m*cos**n`, `tan**m*sec**n`, `cot**m*csc**n`, `sin(2*x)`)
//! and `trig_substitution_rule`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::assume::{Fact, ask};
use crate::build::matching::Repl;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};
use crate::rewrite::Target;

use super::rules::{Kind, Rule};
use super::shape::{needs_legacy_matching, trig_quadratic_candidate};
use super::steps::Step;
use super::util::{IsInteger, find, func_of, is_false, is_true, mget};

/// Which family of powers and products a pattern matches.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    SinCos,
    TanSec,
    CotCsc,
}

/// The truth value of a SymPy boolean: an undecided relational raises
/// `TypeError`, as `bool(Relational)` does.
pub(crate) fn truthy(e: &Expr) -> Result<bool> {
    if is_true(e) {
        return Ok(true);
    }
    if is_false(e) {
        return Ok(false);
    }
    if let Node::Compound(k, _) = e.node()
        && k.is_relational()
    {
        return Err(Error::Type(
            "cannot determine truth value of Relational".into(),
        ));
    }
    Ok(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualTrigContextInternal {
    fn mi_rewrite_rule(&self, integrand: &Expr, x: &Expr, rewritten: Expr) -> Result<Rule>;
    /// `trig_rule`.
    fn mi_trig_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `trig_product_rule`.
    fn trig_product_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `hyperbolic_rule`.
    fn hyperbolic_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `make_wilds(symbol)` and the pattern of a family.
    fn trig_pattern(&self, fam: Family, x: &Expr) -> Result<(Expr, [Expr; 4])>;
    /// `trig_sincos_rule`, `trig_tansec_rule` and `trig_cotcsc_rule`.
    fn trig_family_rule(&self, fam: Family, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// The `multiplexer` of a family: the rewrite of the first condition
    /// that holds.
    #[allow(clippy::too_many_arguments)]
    fn trig_multiplex(
        &self,
        fam: Family,
        a: &Expr,
        b: &Expr,
        m: &Expr,
        n: &Expr,
        integrand: &Expr,
        x: &Expr,
    ) -> Result<Step>;
    /// `trig_sindouble_rule`.
    fn trig_sindouble_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `trig_powers_products_rule`.
    fn trig_powers_products_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `(a.is_number and a > 0) or a.is_positive` (`positive`) and its
    /// negative counterpart.
    fn sign_test(&self, a: &Expr, positive: bool) -> Result<bool>;
    /// `trig_substitution_rule`.
    fn trig_substitution_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
}

impl ManualTrigContextInternal for crate::Context {
    fn mi_rewrite_rule(&self, integrand: &Expr, x: &Expr, rewritten: Expr) -> Result<Rule> {
        let substep = self.integral_steps(&rewritten, x)?;
        Ok(Rule::new(
            integrand,
            x,
            Kind::Rewrite {
                rewritten,
                substep: Box::new(substep),
            },
        ))
    }
    fn mi_trig_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let two = self.int(2);
        if *integrand == self.mf(Func::Sin, x) {
            return Ok(Some(Rule::new(integrand, x, Kind::Sin)));
        }
        if *integrand == self.mf(Func::Cos, x) {
            return Ok(Some(Rule::new(integrand, x, Kind::Cos)));
        }
        if *integrand == self.pow_(&self.mf(Func::Sec, x), &two) {
            return Ok(Some(Rule::new(integrand, x, Kind::Sec2)));
        }
        if *integrand == self.pow_(&self.mf(Func::Csc, x), &two) {
            return Ok(Some(Rule::new(integrand, x, Kind::Csc2)));
        }
        let Some(f) = func_of(integrand) else {
            return Ok(None);
        };
        let arg = || integrand.args()[0].clone();
        let rewritten = match f {
            Func::Tan => self.div_(&self.mf(Func::Sin, &arg()), &self.mf(Func::Cos, &arg())),
            Func::Cot => self.div_(&self.mf(Func::Cos, &arg()), &self.mf(Func::Sin, &arg())),
            Func::Sec | Func::Csc => {
                let a = arg();
                let (s, t) = if f == Func::Sec {
                    (self.mf(Func::Sec, &a), self.mf(Func::Tan, &a))
                } else {
                    (self.mf(Func::Csc, &a), self.mf(Func::Cot, &a))
                };
                self.div_(
                    &self.add_(vec![
                        self.pow_(&s, &two),
                        self.mul_(vec![t.clone(), s.clone()]),
                    ]),
                    &self.add_(vec![s, t]),
                )
            }
            _ => return Ok(None),
        };
        self.mi_rewrite_rule(integrand, x, rewritten).map(Some)
    }
    fn trig_product_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let sec_tan = self.mul_(vec![self.mf(Func::Sec, x), self.mf(Func::Tan, x)]);
        if *integrand == sec_tan {
            return Ok(Some(Rule::new(integrand, x, Kind::SecTan)));
        }
        let csc_cot = self.mul_(vec![self.mf(Func::Csc, x), self.mf(Func::Cot, x)]);
        if *integrand == csc_cot {
            return Ok(Some(Rule::new(integrand, x, Kind::CscCot)));
        }
        Ok(None)
    }
    fn hyperbolic_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let Some(f) = func_of(integrand) else {
            return Ok(None);
        };
        if !super::util::is_hyperbolic(integrand) || integrand.args()[0] != *x {
            return Ok(None);
        }
        let new = |kind| Ok(Some(Rule::new(integrand, x, kind)));
        match f {
            Func::Sinh => return new(Kind::Sinh),
            Func::Cosh => return new(Kind::Cosh),
            _ => {}
        }
        let u = self.dummy(Some("u"), &[], None)?;
        let one = self.one();
        let recip =
            |u: &Expr| Rule::new(&self.div_(&one, u), u, Kind::Reciprocal { base: u.clone() });
        let urule = |rewritten: &Expr, u_func: Expr, substep: Rule| {
            Rule::new(
                rewritten,
                x,
                Kind::U {
                    u_var: u.clone(),
                    u_func,
                    substep: Box::new(substep),
                },
            )
        };
        let rewrite = |rewritten: Expr, substep: Rule| {
            Ok(Some(Rule::new(
                integrand,
                x,
                Kind::Rewrite {
                    rewritten,
                    substep: Box::new(substep),
                },
            )))
        };
        match f {
            Func::Tanh | Func::Coth => {
                let (s, c) = (self.mf(Func::Sinh, x), self.mf(Func::Cosh, x));
                let (rewritten, u_func) = if f == Func::Tanh {
                    (self.div_(&s, &c), c)
                } else {
                    (self.div_(&c, &s), s)
                };
                let step = urule(&rewritten, u_func, recip(&u));
                rewrite(rewritten, step)
            }
            Func::Sech | Func::Csch => {
                let rewritten = self.rewrite(integrand, Target::Tanh)?;
                let u_func = self.mf(Func::Tanh, &self.div_(x, &self.int(2)));
                let sub = if f == Func::Sech {
                    let two = self.int(2);
                    Rule::new(
                        &self.div_(&two, &self.add_(vec![self.pow_(&u, &two), one.clone()])),
                        &u,
                        Kind::Arctan {
                            a: two,
                            b: one.clone(),
                            c: one.clone(),
                        },
                    )
                } else {
                    recip(&u)
                };
                let step = urule(&rewritten, u_func, sub);
                rewrite(rewritten, step)
            }
            _ => Ok(None),
        }
    }
    fn trig_pattern(&self, fam: Family, x: &Expr) -> Result<(Expr, [Expr; 4])> {
        let xs = std::slice::from_ref(x);
        let a = self.mwild("a", xs)?;
        let b = self.mwild("b", xs)?;
        let m = self.mwild_p("m", xs, Arc::new(IsInteger))?;
        let n = self.mwild_p("n", xs, Arc::new(IsInteger))?;
        let (f, g) = match fam {
            Family::SinCos => (Func::Sin, Func::Cos),
            Family::TanSec => (Func::Tan, Func::Sec),
            Family::CotCsc => (Func::Cot, Func::Csc),
        };
        let ax = self.mul_(vec![a.clone(), x.clone()]);
        let bx = self.mul_(vec![b.clone(), x.clone()]);
        let pat = self.mul_(vec![
            self.pow_(&self.mf(f, &ax), &m),
            self.pow_(&self.mf(g, &bx), &n),
        ]);
        Ok((pat, [a, b, m, n]))
    }
    fn trig_family_rule(&self, fam: Family, integrand: &Expr, x: &Expr) -> Result<Step> {
        let one = self.one();
        let integrand = match fam {
            Family::SinCos => integrand.clone(),
            Family::TanSec => self.subs_dict(
                integrand,
                &[(
                    self.div_(&one, &self.mf(Func::Cos, x)),
                    self.mf(Func::Sec, x),
                )],
            )?,
            Family::CotCsc => self.subs_dict(
                integrand,
                &[
                    (
                        self.div_(&one, &self.mf(Func::Sin, x)),
                        self.mf(Func::Csc, x),
                    ),
                    (
                        self.div_(&one, &self.mf(Func::Tan, x)),
                        self.mf(Func::Cot, x),
                    ),
                    (
                        self.div_(&self.mf(Func::Cos, x), &self.mf(Func::Tan, x)),
                        self.mf(Func::Cot, x),
                    ),
                ],
            )?,
        };
        let funcs: [Func; 2] = match fam {
            Family::SinCos => [Func::Sin, Func::Cos],
            Family::TanSec => [Func::Tan, Func::Sec],
            Family::CotCsc => [Func::Cot, Func::Csc],
        };
        let has = crate::traverse::post_order(std::slice::from_ref(&integrand))
            .iter()
            .any(|n| matches!(func_of(n), Some(f) if funcs.contains(&f)));
        if !has {
            return Ok(None);
        }
        let (pat, wilds) = self.trig_pattern(fam, x)?;
        let Some(m) = self.pattern_match(&integrand, &pat, false)? else {
            return Ok(None);
        };
        let get = |w: &Expr, m: &Repl| mget(m, w).unwrap_or_else(|| self.zero());
        let [a, b, mm, n] = wilds.map(|w| get(&w, &m));
        self.trig_multiplex(fam, &a, &b, &mm, &n, &integrand, x)
    }
    #[allow(clippy::too_many_arguments)]
    fn trig_multiplex(
        &self,
        fam: Family,
        a: &Expr,
        b: &Expr,
        m: &Expr,
        n: &Expr,
        integrand: &Expr,
        x: &Expr,
    ) -> Result<Step> {
        let int = |k: i64| self.int(k);
        let even = |e: &Expr| ask(e, Fact::Even) == Some(true);
        let odd = |e: &Expr| ask(e, Fact::Odd) == Some(true);
        let nonneg = |e: &Expr| ask(e, Fact::Nonnegative) == Some(true);
        let ge = |e: &Expr, k: i64| -> Result<bool> {
            let r = self.relational(crate::expr::Compound::GreaterThan, e, &int(k))?;
            truthy(&r)
        };
        let ax = self.mul_(vec![a.clone(), x.clone()]);
        let bx = self.mul_(vec![b.clone(), x.clone()]);
        let half = |e: &Expr| self.div_(e, &int(2));
        let rewritten = match fam {
            Family::SinCos => {
                if even(m) && even(n) && nonneg(m) && nonneg(n) {
                    let c2a = self.mf(Func::Cos, &self.mul_(vec![int(2), ax.clone()]));
                    let c2b = self.mf(Func::Cos, &self.mul_(vec![int(2), bx.clone()]));
                    self.mul_(vec![
                        self.pow_(&half(&self.sub_(&int(1), &c2a)), &half(m)),
                        self.pow_(&half(&self.add_(vec![int(1), c2b])), &half(n)),
                    ])
                } else if odd(m) && ge(m, 3)? {
                    let ca = self.mf(Func::Cos, &ax);
                    self.mul_(vec![
                        self.pow_(
                            &self.sub_(&int(1), &self.pow_(&ca, &int(2))),
                            &half(&self.sub_(m, &int(1))),
                        ),
                        self.mf(Func::Sin, &ax),
                        self.pow_(&self.mf(Func::Cos, &bx), n),
                    ])
                } else if odd(n) && ge(n, 3)? {
                    let sb = self.mf(Func::Sin, &bx);
                    self.mul_(vec![
                        self.pow_(
                            &self.sub_(&int(1), &self.pow_(&sb, &int(2))),
                            &half(&self.sub_(n, &int(1))),
                        ),
                        self.mf(Func::Cos, &bx),
                        self.pow_(&self.mf(Func::Sin, &ax), m),
                    ])
                } else {
                    return Ok(None);
                }
            }
            Family::TanSec => {
                if odd(m) {
                    let sa = self.mf(Func::Sec, &ax);
                    self.mul_(vec![
                        self.pow_(
                            &self.sub_(&self.pow_(&sa, &int(2)), &int(1)),
                            &half(&self.sub_(m, &int(1))),
                        ),
                        self.mf(Func::Tan, &ax),
                        self.pow_(&self.mf(Func::Sec, &bx), n),
                    ])
                } else if even(n) && ge(n, 4)? {
                    let tb = self.mf(Func::Tan, &bx);
                    self.mul_(vec![
                        self.pow_(
                            &self.add_(vec![int(1), self.pow_(&tb, &int(2))]),
                            &self.sub_(&half(n), &int(1)),
                        ),
                        self.pow_(&self.mf(Func::Sec, &bx), &int(2)),
                        self.pow_(&self.mf(Func::Tan, &ax), m),
                    ])
                } else if *m == int(2) && n.is_zero() {
                    self.sub_(&self.pow_(&self.mf(Func::Sec, &ax), &int(2)), &int(1))
                } else {
                    return Ok(None);
                }
            }
            Family::CotCsc => {
                if odd(m) {
                    let ca = self.mf(Func::Csc, &ax);
                    self.mul_(vec![
                        self.pow_(
                            &self.sub_(&self.pow_(&ca, &int(2)), &int(1)),
                            &half(&self.sub_(m, &int(1))),
                        ),
                        self.mf(Func::Cot, &ax),
                        self.pow_(&self.mf(Func::Csc, &bx), n),
                    ])
                } else if even(n) && ge(n, 4)? {
                    let cb = self.mf(Func::Cot, &bx);
                    self.mul_(vec![
                        self.pow_(
                            &self.add_(vec![int(1), self.pow_(&cb, &int(2))]),
                            &self.sub_(&half(n), &int(1)),
                        ),
                        self.pow_(&self.mf(Func::Csc, &bx), &int(2)),
                        self.pow_(&self.mf(Func::Cot, &ax), m),
                    ])
                } else {
                    return Ok(None);
                }
            }
        };
        if rewritten == *integrand {
            return Ok(None);
        }
        self.mi_rewrite_rule(integrand, x, rewritten).map(Some)
    }
    fn trig_sindouble_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let s2 = self.mf(Func::Sin, &self.mul_(vec![self.int(2), x.clone()]));
        let a = self.mwild("a", std::slice::from_ref(&s2))?;
        if self
            .pattern_match(integrand, &self.mul_(vec![s2.clone(), a]), false)?
            .is_none()
        {
            return Ok(None);
        }
        let sin_double = self.div_(
            &self.mul_(vec![
                self.int(2),
                self.mf(Func::Sin, x),
                self.mf(Func::Cos, x),
            ]),
            &s2,
        );
        self.integral_steps(&self.mul_(vec![integrand.clone(), sin_double]), x)
            .map(Some)
    }
    fn trig_powers_products_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        for fam in [Family::SinCos, Family::TanSec, Family::CotCsc] {
            if let Some(r) = self.trig_family_rule(fam, integrand, x)? {
                return Ok(Some(r));
            }
        }
        self.trig_sindouble_rule(integrand, x)
    }
    fn sign_test(&self, a: &Expr, positive: bool) -> Result<bool> {
        // bela correction: SymPy 1.14 compares a non-real number such as
        // `-I` (from `sqrt(x**2 - I)`) with 0 and raises TypeError; such a
        // number is neither positive nor negative, so the rule just doesn't
        // apply (docs/known-differences-index.md, "trig substitution with non-real
        // coefficients"). NaN, from a step that divided by 0, has no sign either.
        if matches!(a.node(), Node::Special(Special::NaN)) {
            return Ok(false);
        }
        if crate::assume::is_number(a) && ask(a, Fact::ExtendedReal) != Some(false) {
            let r = if positive {
                self.mgt(a, &self.zero())?
            } else {
                self.mlt(a, &self.zero())?
            };
            if truthy(&r)? {
                return Ok(true);
            }
        }
        let f = if positive {
            Fact::Positive
        } else {
            Fact::Negative
        };
        Ok(ask(a, f) == Some(true))
    }
    fn trig_substitution_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let zero = self.zero();
        let excl = [zero.clone(), x.clone()];
        let wa = self.mwild("a", &excl)?;
        let wb = self.mwild("b", &excl)?;
        let theta = self.dummy(Some("theta"), &[], None)?;
        let legacy = needs_legacy_matching(integrand);
        let candidates = find(integrand, |e| trig_quadratic_candidate(e, x, legacy));
        if candidates.is_empty() {
            return Ok(None);
        }
        let target = self.add_(vec![
            wa.clone(),
            self.mul_(vec![wb.clone(), self.pow_(x, &self.int(2))]),
        ]);
        let mut matches = vec![];
        for e in candidates {
            if let Some(bindings) = self.pattern_match(&e, &target, false)? {
                matches.push((e, bindings));
            }
        }
        for (e, bindings) in matches {
            // Preserve the original second matching pass for validation
            // inputs; it may rebuild and validate nonfinite coefficients.
            let m = if legacy {
                // It may find nothing although the first pass did.
                self.pattern_match(&e, &target, false)?.unwrap_or(bindings)
            } else {
                bindings
            };
            let a = mget(&m, &wa).unwrap_or_else(|| zero.clone());
            let b = mget(&m, &wb).unwrap_or_else(|| zero.clone());
            let (ap, bp) = (self.sign_test(&a, true)?, self.sign_test(&b, true)?);
            let (an, bn) = (self.sign_test(&a, false)?, self.sign_test(&b, false)?);
            let theta_f = |f: Func| self.mf(f, &theta);
            let (x_func, restriction) = if ap && bp {
                // a**2 + b*x**2. Assume sec(theta) > 0, -pi/2 < theta < pi/2
                (
                    self.mul_(vec![
                        self.div_(&self.msqrt(&a), &self.msqrt(&b)),
                        theta_f(Func::Tan),
                    ]),
                    self.strue(),
                )
            } else if (ap && bn) || (an && bp) {
                // a**2 - b*x**2: x = c*sin(theta); b*x**2 - a**2:
                // x = c*sec(theta)
                let (constant, f) = if ap {
                    (
                        self.div_(&self.msqrt(&a), &self.msqrt(&self.neg_(&b))),
                        Func::Sin,
                    )
                } else {
                    (
                        self.div_(&self.msqrt(&self.neg_(&a)), &self.msqrt(&b)),
                        Func::Sec,
                    )
                };
                // bela correction (SymPy 1.14 reuses the sine case's
                // `-c < x < c`): replacing sqrt(sec(theta)**2 - 1) by
                // tan(theta) and theta by acos(c/x) holds for x > c only.
                // See docs/known-differences-index.md ("sec substitution restriction").
                let restriction = if f == Func::Sec {
                    self.mgt(x, &constant)?
                } else {
                    self.mand(vec![
                        self.mgt(x, &self.neg_(&constant))?,
                        self.mlt(x, &constant)?,
                    ])?
                };
                (self.mul_(vec![constant, theta_f(f)]), restriction)
            } else {
                continue;
            };
            // Manually simplify sqrt(trig(theta)**2) to trig(theta)
            // Valid due to assumed domain restriction
            let mut substitutions: Vec<(Expr, Expr)> = vec![];
            for f in [
                Func::Sin,
                Func::Cos,
                Func::Tan,
                Func::Sec,
                Func::Csc,
                Func::Cot,
            ] {
                let ft = theta_f(f);
                for (k, v) in [
                    (self.msqrt(&self.pow_(&ft, &self.int(2))), ft.clone()),
                    (
                        self.msqrt(&self.pow_(&ft, &self.int(-2))),
                        self.div_(&self.one(), &ft),
                    ),
                ] {
                    match substitutions.iter_mut().find(|(o, _)| *o == k) {
                        Some(p) => p.1 = v,
                        None => substitutions.push((k, v)),
                    }
                }
            }
            let replaced = self.trigsimp(&self.msubs(integrand, x, &x_func)?, "matching", false)?;
            let replaced = self.manual_subs(&replaced, &substitutions)?;
            if super::super::has(&replaced, x) {
                continue;
            }
            let replaced = self.mul_(vec![replaced, self.manual_diff(&x_func, &theta)?]);
            let mut replaced = self.trigsimp(&replaced, "matching", false)?;
            let sec = self.div_(&self.one(), &theta_f(Func::Cos));
            if super::super::has(&replaced, &sec) {
                replaced = self.mxreplace(&replaced, &[(sec, theta_f(Func::Sec))])?;
            }
            let substep = self.integral_steps(&replaced, &theta)?;
            if !substep.contains_dont_know() {
                return Ok(Some(Rule::new(
                    integrand,
                    x,
                    Kind::TrigSubstitution {
                        theta: theta.clone(),
                        func: x_func,
                        rewritten: replaced,
                        substep: Box::new(substep),
                        restriction,
                    },
                )));
            }
        }
        Ok(None)
    }
}

//! Integration by parts: `_parts_rule` (the LIATE choice of `u`) and
//! `parts_rule` (with cyclic integration by parts).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};

use super::rules::{Kind, Rule};
use super::steps::Step;
use super::util::{args, func_of, is_func, is_inverse_trig, is_orthogonal_poly, is_trig};

/// `(u, dv, v, du, v_step)`.
pub type Parts = (Expr, Expr, Expr, Expr, Rule);

/// The LIATE order: log, inverse trig, algebraic, trigonometric,
/// exponential.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Liate {
    Log,
    InverseTrig,
    Algebraic,
    SinCos,
    Exp,
}

const LIATE: [Liate; 5] = [
    Liate::Log,
    Liate::InverseTrig,
    Liate::Algebraic,
    Liate::SinCos,
    Liate::Exp,
];

fn in_class(e: &Expr, l: Liate) -> bool {
    match l {
        Liate::Log => is_func(e, Func::Log),
        Liate::InverseTrig => is_inverse_trig(e),
        Liate::SinCos => matches!(func_of(e), Some(Func::Sin | Func::Cos)),
        Liate::Exp => is_func(e, Func::Exp),
        Liate::Algebraic => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ManualPartsContext {
    /// `_parts_rule(integrand, symbol)`: `(u, dv, v, du, v_step)`.
    fn parts_rule_inner(&self, integrand: &Expr, x: &Expr) -> Result<Option<Parts>>;
}

impl ManualPartsContext for crate::Context {
    fn parts_rule_inner(&self, integrand: &Expr, x: &Expr) -> Result<Option<Parts>> {
        let dummy = self.dummy(Some("temporary"), &[], None)?;
        let one = self.one();
        // we can integrate log(x) and atan(x) by setting dv = 1
        let integrand = if is_func(integrand, Func::Log) || is_inverse_trig(integrand) {
            self.mul_(vec![dummy.clone(), integrand.clone()])
        } else {
            integrand.clone()
        };
        for (index, &rule) in LIATE.iter().enumerate() {
            let Some((u, dv)) = self.liate(rule, &integrand, x)? else {
                continue;
            };
            // Don't pick u to be a constant if possible
            if !self.mfs(&u, x) && !super::super::has(&u, &dummy) {
                return Ok(None);
            }
            let u = self.msubs(&u, &dummy, &one)?;
            let dv = self.msubs(&dv, &dummy, &one)?;
            // Don't pick a non-polynomial algebraic to be differentiated
            if rule == Liate::Algebraic && !self.mis_poly(&u, std::slice::from_ref(x)) {
                return Ok(None);
            }
            // Don't trade one logarithm for another
            if is_func(&u, Func::Log) {
                let rec_dv = self.div_(&one, &dv);
                if self.mis_poly(&rec_dv, std::slice::from_ref(x))
                    && self.degree_in(&rec_dv, x)? == one
                {
                    return Ok(None);
                }
            }
            // Can integrate a polynomial times OrthogonalPolynomial
            if rule == Liate::Algebraic
                && (matches!(dv.node(), Node::Compound(Compound::Derivative, _))
                    || crate::traverse::post_order(std::slice::from_ref(&dv))
                        .iter()
                        .any(is_trig)
                    || is_orthogonal_poly(&dv))
            {
                let v_step = self.integral_steps(&dv, x)?;
                if v_step.contains_dont_know() {
                    return Ok(None);
                }
                let du = self.mdiff(&u, x)?;
                let v = self.manual_eval(&v_step)?;
                return Ok(Some((u, dv, v, du, v_step)));
            }
            // make sure dv is amenable to integration
            let sincos_exp = rule == Liate::Algebraic && {
                let a = args(&dv);
                !a.is_empty()
                    && a.iter()
                        .all(|a| matches!(func_of(a), Some(Func::Sin | Func::Cos | Func::Exp)))
            };
            let mut accept = false;
            if index < 2 || sincos_exp {
                accept = true;
            } else {
                for &lrule in &LIATE[index + 1..] {
                    if let Some((r0, _)) = self.liate(lrule, &integrand, x)?
                        && self.equals(&self.msubs(&r0, &dummy, &one)?, &dv)? == Some(true)
                    {
                        accept = true;
                        break;
                    }
                }
            }
            if accept {
                let du = self.mdiff(&u, x)?;
                let v_step = self.integral_steps(&self.msimplify(&dv)?, x)?;
                if !v_step.contains_dont_know() {
                    let v = self.manual_eval(&v_step)?;
                    return Ok(Some((u, dv, v, du, v_step)));
                }
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualPartsContextInternal {
    /// A LIATE rule: `(u, dv)` or `None`.
    fn liate(&self, l: Liate, integrand: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>>;
    /// `parts_rule`.
    fn parts_rule(&self, integrand0: &Expr, x: &Expr) -> Result<Step>;
    fn make_second_step(&self, steps: &[Parts], integrand: &Expr, x: &Expr) -> Result<Rule>;
}

impl ManualPartsContextInternal for crate::Context {
    fn liate(&self, l: Liate, integrand: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
        if l == Liate::Algebraic {
            // pull_out_algebraic
            let integrand = self.together(&self.mcancel(integrand)?)?;
            let algebraic: Vec<Expr> = match integrand.node() {
                Node::Mul(_) => args(&integrand)
                    .into_iter()
                    .filter(|a| self.mis_alg(a, std::slice::from_ref(x)))
                    .collect(),
                _ => vec![],
            };
            if algebraic.is_empty() {
                return Ok(None);
            }
            let u = self.mul_(algebraic);
            let dv = self.mcancel(&self.div_(&integrand, &u))?;
            return Ok(Some((u, dv)));
        }
        // pull_out_u
        let has = crate::traverse::post_order(std::slice::from_ref(integrand))
            .iter()
            .any(|n| in_class(n, l));
        if !has {
            return Ok(None);
        }
        let us: Vec<Expr> = args(integrand)
            .into_iter()
            .filter(|a| in_class(a, l))
            .collect();
        if us.is_empty() {
            return Ok(None);
        }
        let u = self.mul_(us);
        let dv = self.div_(integrand, &u);
        Ok(Some((u, dv)))
    }
    fn parts_rule(&self, integrand0: &Expr, x: &Expr) -> Result<Step> {
        let (constant, integrand) = self.as_coeff_mul(integrand0);
        let constant = constant.expr(self);
        let one = self.one();
        let Some(result) = self.parts_rule_inner(&integrand, x)? else {
            return Ok(None);
        };
        let mut steps: Vec<Parts> = vec![result.clone()];
        let (u, _, v, du, _) = result;
        if super::super::is_integral(&v) {
            return Ok(None);
        }
        // Set a limit on the number of times u can be used
        if matches!(
            func_of(&u),
            Some(Func::Sin | Func::Cos | Func::Exp | Func::Sinh | Func::Cosh)
        ) {
            let z = self.manual_cache_dummy()?;
            let key = self.mxreplace(&u, &[(x.clone(), z)])?;
            if self.parts_u_count(&key) > 2 {
                return Ok(None);
            }
            self.parts_u_bump(&key);
        }
        let with_constant = |rule: Rule| -> Rule {
            if constant != one {
                Rule::new(
                    &self.mul_(vec![constant.clone(), integrand.clone()]),
                    x,
                    Kind::ConstantTimes {
                        constant: constant.clone(),
                        other: integrand.clone(),
                        substep: Box::new(rule),
                    },
                )
            } else {
                rule
            }
        };
        let (mut v, mut du) = (v, du);
        // Try cyclic integration by parts a few times
        for _ in 0..4 {
            let coefficient =
                self.mcancel(&self.div_(&self.mul_(vec![v.clone(), du.clone()]), &integrand))?;
            if coefficient == one || crate::decimals::is_nearly_one(&coefficient) {
                break;
            }
            if !self.mfs(&coefficient, x) {
                let n = steps.len() as i64;
                let parts_rules = steps
                    .iter()
                    .map(|(u, dv, _, _, v_step)| Rule {
                        integrand: None,
                        variable: None,
                        kind: Kind::Parts {
                            u: u.clone(),
                            dv: dv.clone(),
                            v_step: Box::new(v_step.clone()),
                            second_step: None,
                        },
                    })
                    .collect();
                let sign = if n % 2 == 0 {
                    one.clone()
                } else {
                    self.int(-1)
                };
                let rule = Rule::new(
                    &integrand,
                    x,
                    Kind::CyclicParts {
                        parts_rules,
                        coefficient: self.mul_(vec![sign, coefficient]),
                    },
                );
                return Ok(Some(with_constant(rule)));
            }
            // _parts_rule is sensitive to constants, factor it out
            let (next_constant, next_integrand) =
                self.as_coeff_mul(&self.mul_(vec![v.clone(), du.clone()]));
            let next_constant = next_constant.expr(self);
            match self.parts_rule_inner(&next_integrand, x)? {
                Some((u, dv, v2, du2, v_step)) => {
                    let u = self.mul_(vec![u, next_constant.clone()]);
                    let du2 = self.mul_(vec![du2, next_constant]);
                    steps.push((u, dv, v2.clone(), du2.clone(), v_step));
                    v = v2;
                    du = du2;
                }
                None => break,
            }
        }
        let first = steps[0].clone();
        let rest = &steps[1..];
        let (u, dv, v, du, v_step) = first;
        let second = self.make_second_step(rest, &self.mul_(vec![v, du]), x)?;
        let rule = Rule::new(
            &integrand,
            x,
            Kind::Parts {
                u,
                dv,
                v_step: Box::new(v_step),
                second_step: Some(Box::new(second)),
            },
        );
        Ok(Some(with_constant(rule)))
    }
    fn make_second_step(&self, steps: &[Parts], integrand: &Expr, x: &Expr) -> Result<Rule> {
        let Some(((u, dv, v, du, v_step), rest)) = steps.split_first() else {
            return self.integral_steps(integrand, x);
        };
        let second = self.make_second_step(rest, &self.mul_(vec![v.clone(), du.clone()]), x)?;
        Ok(Rule::new(
            integrand,
            x,
            Kind::Parts {
                u: u.clone(),
                dv: dv.clone(),
                v_step: Box::new(v_step.clone()),
                second_step: Some(Box::new(second)),
            },
        ))
    }
}

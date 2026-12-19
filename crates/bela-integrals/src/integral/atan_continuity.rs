//! Constant-jump corrections for real antiderivatives containing atan.
//! Correct the jump of the whole polynomial, never substitute a shifted atan
//! inside powers or variable-dependent coefficients.
//!
//! Ported from SymPy's `integrals.py`, Copyright (c) SymPy Development
//! Team, BSD-3-Clause. The correction is applied only on real definite paths.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::super::has;
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::traverse::post_order;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

type Terms = Vec<(Vec<usize>, Expr)>;

fn terms(c: &Context, e: &Expr, generators: &[Expr]) -> Result<Option<Terms>> {
    match c.poly_new(e, generators, None) {
        Ok(p) => Ok(Some(c.poly_terms(&p))),
        Err(Error::Polynomial(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralAtanContinuityContext {
    /// Add the constant jumps of real atan polynomials at tan/cot poles.
    fn atan_tan_continuity(&self, anti: &Expr, x: &Expr) -> Result<Expr>;
}

impl IntegralAtanContinuityContext for crate::Context {
    fn atan_tan_continuity(&self, anti: &Expr, x: &Expr) -> Result<Expr> {
        self.check(anti)?;
        self.check(x)?;
        if let Node::Func(Func::Piecewise, branches) = anti.node() {
            let mut mapped = vec![];
            for branch in branches {
                let pair = branch.args();
                mapped.push(
                    self.expr_cond_pair_new(&self.atan_tan_continuity(&pair[0], x)?, &pair[1])?,
                );
            }
            return Ok(self.func_(Func::Piecewise, mapped));
        }
        if facts(x).extended_real() != Some(true) {
            return Ok(anti.clone());
        }
        let pi = self.special(Special::Pi);
        let half_pi = self.div_(&pi, &self.int(2));
        let mut atans = vec![];
        for n in post_order(std::slice::from_ref(anti)) {
            if matches!(n.node(), Node::Func(Func::Atan, _)) && !atans.contains(&n) {
                atans.push(n);
            }
        }
        let mut result = anti.clone();
        for atan in atans {
            let Some(correction) = self.atan_floor_correction(&atan.args()[0], x)? else {
                continue;
            };
            let a = self.dummy(Some("A"), &[], None)?;
            let polynomial = self.xreplace1(&result, &atan, &a);
            let Some(coefficients) = terms(self, &polynomial, std::slice::from_ref(&a))? else {
                continue;
            };
            let mut jump = vec![];
            let mut constant = true;
            for (degree, coeff) in coefficients {
                let k = degree[0];
                if k == 0 {
                    continue;
                }
                let coeff = self.cancel(&coeff, &[])?;
                if has(&coeff, x) {
                    constant = false;
                    break;
                }
                if k % 2 == 1 {
                    jump.push(self.mul_(vec![
                        self.int(2),
                        coeff,
                        self.pow_(&half_pi, &self.integer(num_bigint::BigInt::from(k))),
                    ]));
                }
            }
            if constant && !jump.is_empty() {
                let multiplier = self.div_(&self.add_(jump), &pi);
                result = self.add_(vec![result, self.mul_(vec![multiplier, correction])]);
            }
        }
        Ok(result)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntegralAtanContinuityContextInternal {
    /// Determine jumps of linear combinations of tan/cot, including shared
    /// pole lattices. Ambiguous signs, complex poles and unhandled overlapping
    /// lattices are left unchanged rather than applying a speculative step.
    fn atan_floor_correction(&self, arg: &Expr, x: &Expr) -> Result<Option<Expr>>;
    fn atan_shared_poles(&self, terms: Vec<(Expr, Expr)>, x: &Expr) -> Result<Option<Expr>>;
}

impl IntegralAtanContinuityContextInternal for crate::Context {
    fn atan_floor_correction(&self, arg: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let mut parts = vec![];
        for node in post_order(std::slice::from_ref(arg)) {
            if matches!(node.node(), Node::Func(Func::Tan | Func::Cot, _))
                && has(&node, x)
                && !parts.contains(&node)
            {
                parts.push(node);
            }
        }
        if parts.is_empty() {
            return Ok(None);
        }
        crate::order::ordered(&mut parts);
        let Some(polynomial) = terms(self, arg, &parts)? else {
            return Ok(None);
        };
        let mut coefficients = vec![self.zero(); parts.len()];
        let mut rest = self.zero();
        for (degree, value) in polynomial {
            if degree.iter().sum::<usize>() > 1 {
                return Ok(None);
            }
            if let Some(i) = degree.iter().position(|k| *k == 1) {
                coefficients[i] = value;
            } else {
                rest = value;
            }
        }
        let pi = self.special(Special::Pi);
        let mut pole_terms = vec![];
        for (part, coeff) in parts.iter().zip(coefficients) {
            let a = &part.args()[0];
            if facts(&coeff).extended_real() != Some(true) || facts(a).extended_real() != Some(true)
            {
                return Ok(None);
            }
            let tan = matches!(part.node(), Node::Func(Func::Tan, _));
            if has(&rest, x) && facts(&rest).finite() != Some(true) {
                let slope = self.diff1(a, x)?;
                if has(&slope, x) || facts(&slope).zero() != Some(false) {
                    return Ok(None);
                }
                let n = self.dummy(Some("n"), &[(crate::assume::Fact::Integer, true)], None)?;
                let mut poles = self.div_(
                    &self.sub_(
                        &self.mul_(vec![n, pi.clone()]),
                        &self.subs_(a, x, &self.zero())?,
                    ),
                    &slope,
                );
                if tan {
                    poles = self.add_(vec![
                        poles,
                        self.div_(&pi, &self.mul_(vec![self.int(2), slope])),
                    ]);
                }
                if facts(&self.subs_(&rest, x, &poles)?).finite() != Some(true) {
                    return Ok(None);
                }
            }
            let coeff = if tan { coeff } else { self.neg_(&coeff) };
            let numerator = if tan {
                self.add_(vec![a.clone(), self.div_(&pi, &self.int(2))])
            } else {
                a.clone()
            };
            pole_terms.push((coeff, self.div_(&numerator, &pi)));
        }
        if pole_terms.len() == 1 {
            let (coeff, phi) = pole_terms.remove(0);
            let sign = self.func_(Func::Sign, vec![coeff]);
            if has(&sign, x) {
                return Ok(None);
            }
            return Ok(Some(self.mul_(vec![
                sign,
                pi,
                self.func_(Func::Floor, vec![phi]),
            ])));
        }
        self.atan_shared_poles(pole_terms, x)
    }
    fn atan_shared_poles(&self, terms: Vec<(Expr, Expr)>, x: &Expr) -> Result<Option<Expr>> {
        struct Group {
            coeff: Expr,
            phi: Expr,
            origin: Expr,
            period: Expr,
        }
        let mut groups: Vec<Group> = vec![];
        let mut overlaps: Vec<(usize, usize, BigRational, BigInt)> = vec![];
        for (coeff, phi) in terms {
            let slope = self.diff1(&phi, x)?;
            if has(&coeff, x) || has(&slope, x) || facts(&slope).zero() != Some(false) {
                return Ok(None);
            }
            let origin = self.neg_(&self.div_(&self.subs_(&phi, x, &self.zero())?, &slope));
            let period = self.div_(&self.one(), &slope);
            let mut new_overlaps = vec![];
            let mut merged = false;
            let next_group = groups.len();
            for (i, group) in groups.iter_mut().enumerate() {
                let ratio_expr = self.div_(&group.period, &period);
                let Some(ratio) = ratio_expr.as_number().and_then(|n| n.to_big_rational()) else {
                    return Ok(None);
                };
                let common = self.div_(&period, &self.integer(ratio.denom().clone()));
                let shift = self.expand(&self.div_(&self.sub_(&origin, &group.origin), &common))?;
                match facts(&shift).integer() {
                    Some(false) => continue,
                    None => return Ok(None),
                    Some(true) => {}
                }
                if ratio.abs().is_one() {
                    group.coeff = self.add_(vec![
                        group.coeff.clone(),
                        self.mul_(vec![ratio_expr, coeff.clone()]),
                    ]);
                    merged = true;
                    break;
                }
                let k = if ratio.denom().is_one() {
                    BigInt::zero()
                } else {
                    let Some(shift) = shift
                        .as_number()
                        .and_then(|n| n.to_big_rational())
                        .filter(|n| n.is_integer())
                    else {
                        return Ok(None);
                    };
                    let inverse = ratio.numer().extended_gcd(ratio.denom()).x;
                    (shift.to_integer() * inverse).mod_floor(ratio.denom())
                };
                new_overlaps.push((i, next_group, ratio, k));
            }
            if !merged {
                groups.push(Group {
                    coeff,
                    phi,
                    origin,
                    period,
                });
                overlaps.extend(new_overlaps);
            }
        }
        let pi = self.special(Special::Pi);
        let sign = |e: &Expr| self.func_(Func::Sign, vec![e.clone()]);
        let mut result = vec![];
        for group in &groups {
            if facts(&group.coeff).zero() != Some(true) {
                result.push(self.mul_(vec![
                    sign(&group.coeff),
                    pi.clone(),
                    self.func_(Func::Floor, vec![group.phi.clone()]),
                ]));
            }
        }
        let mut seen = vec![];
        for (g, h, ratio, k) in overlaps {
            if seen.contains(&g) || seen.contains(&h) {
                return Ok(None);
            }
            seen.extend([g, h]);
            let cg = &groups[g].coeff;
            let ratio_expr = self.div_(
                &self.integer(ratio.numer().clone()),
                &self.integer(ratio.denom().clone()),
            );
            let ch = self.div_(&groups[h].coeff, &ratio_expr);
            let coefficient = self.sub_(
                &self.sub_(&sign(&self.add_(vec![cg.clone(), ch.clone()])), &sign(cg)),
                &sign(&ch),
            );
            let arg = self.div_(
                &self.sub_(&groups[g].phi, &self.integer(k)),
                &self.integer(ratio.denom().clone()),
            );
            result.push(self.mul_(vec![
                coefficient,
                pi.clone(),
                self.func_(Func::Floor, vec![arg]),
            ]));
        }
        Ok(Some(self.add_(result)))
    }
}

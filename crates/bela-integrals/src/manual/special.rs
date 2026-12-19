//! The special-function rules of `manualintegrate`
//! (`special_function_rule`: `Ei`, `Ci`, `Chi`, `Si`, `Shi`, `li`, `erf`,
//! the Fresnel integrals, `uppergamma`, `polylog`, the elliptic
//! integrals), `orthogonal_poly_rule`, `heaviside_rule` and
//! `dirac_delta_rule`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};

use super::rules::{IKind, Kind, Rule};
use super::steps::Step;
use super::util::{NotNonnegInteger, NotZero, func_of, int_value, is_func, is_true, mget};

/// The rule a special-function pattern gives.
#[derive(Clone, Copy)]
pub(crate) enum Special {
    I(IKind),
    Erf,
    FresnelS,
    FresnelC,
    UpperGamma,
    Polylog,
    EllipticF,
    EllipticE,
}

/// The class `isinstance(_integrand, type_)` tests.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Type {
    Mul,
    Pow,
    Func(Func),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualSpecialContextInternal {
    /// `special_function_rule`.
    fn special_function_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    fn special_rule(&self, integrand: &Expr, x: &Expr, rule: Special, v: &[Expr]) -> Result<Rule>;
    /// `orthogonal_poly_rule`.
    fn orthogonal_poly_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `heaviside_rule`.
    fn heaviside_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `dirac_delta_rule`.
    fn dirac_delta_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
}

impl ManualSpecialContextInternal for crate::Context {
    fn special_function_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let s = self.dummy(Some("x"), &[], None)?;
        let xs = std::slice::from_ref(&s);
        let a = self.mwild_p("a", xs, Arc::new(NotZero))?;
        let b = self.mwild("b", xs)?;
        let c = self.mwild("c", xs)?;
        let d = self.mwild_p("d", xs, Arc::new(NotZero))?;
        let e = self.mwild_p("e", xs, Arc::new(NotNonnegInteger))?;
        let wilds = [a.clone(), b.clone(), c.clone(), d.clone(), e.clone()];
        let _integrand = self.msubs(integrand, x, &s)?;
        let ty = match _integrand.node() {
            Node::Mul(_) => Type::Mul,
            Node::Pow(_) => Type::Pow,
            Node::Func(f, _) => Type::Func(*f),
            _ => return Ok(None),
        };
        let uf = |f: Func, arg: &Expr| self.func_unevaluated(f, std::slice::from_ref(arg));
        let int = |k: i64| self.int(k);
        let linear = self.add_(vec![self.mul_(vec![a.clone(), s.clone()]), b.clone()]);
        let quadratic = self.add_(vec![
            self.mul_(vec![a.clone(), self.pow_(&s, &int(2))]),
            self.mul_(vec![b.clone(), s.clone()]),
            c.clone(),
        ]);
        let over_s = |e: Expr| self.div_(&e, &s);
        let sin2 = self.pow_(&uf(Func::Sin, &s)?, &int(2));
        let ell = self.sub_(&a, &self.mul_(vec![d.clone(), sin2]));
        let patterns: Vec<(Type, Expr, Special)> = vec![
            (
                Type::Mul,
                over_s(uf(Func::Exp, &linear)?),
                Special::I(IKind::Ei),
            ),
            (
                Type::Mul,
                over_s(uf(Func::Cos, &linear)?),
                Special::I(IKind::Ci),
            ),
            (
                Type::Mul,
                over_s(uf(Func::Cosh, &linear)?),
                Special::I(IKind::Chi),
            ),
            (
                Type::Mul,
                over_s(uf(Func::Sin, &linear)?),
                Special::I(IKind::Si),
            ),
            (
                Type::Mul,
                over_s(uf(Func::Sinh, &linear)?),
                Special::I(IKind::Shi),
            ),
            (
                Type::Pow,
                self.div_(&self.one(), &uf(Func::Log, &linear)?),
                Special::I(IKind::Li),
            ),
            (
                Type::Func(Func::Exp),
                uf(Func::Exp, &quadratic)?,
                Special::Erf,
            ),
            (
                Type::Func(Func::Sin),
                uf(Func::Sin, &quadratic)?,
                Special::FresnelS,
            ),
            (
                Type::Func(Func::Cos),
                uf(Func::Cos, &quadratic)?,
                Special::FresnelC,
            ),
            (
                Type::Mul,
                self.mul_(vec![
                    self.pow_(&s, &e),
                    uf(Func::Exp, &self.mul_(vec![a.clone(), s.clone()]))?,
                ]),
                Special::UpperGamma,
            ),
            (
                Type::Mul,
                over_s(self.func_unevaluated(
                    Func::Polylog,
                    &[b.clone(), self.mul_(vec![a.clone(), s.clone()])],
                )?),
                Special::Polylog,
            ),
            (
                Type::Pow,
                self.div_(&self.one(), &self.msqrt(&ell)),
                Special::EllipticF,
            ),
            (Type::Pow, self.msqrt(&ell), Special::EllipticE),
        ];
        for (t, pat, rule) in patterns {
            if t != ty {
                continue;
            }
            let Some(m) = self.pattern_match(&_integrand, &pat, false)? else {
                continue;
            };
            if m.0.is_empty() {
                continue;
            }
            let vals: Vec<Expr> = wilds.iter().filter_map(|w| mget(&m, w)).collect();
            if matches!(rule, Special::EllipticF | Special::EllipticE) {
                // constraint: a != d
                if vals.len() == 2 && vals[0] == vals[1] {
                    continue;
                }
            }
            return self.special_rule(integrand, x, rule, &vals).map(Some);
        }
        Ok(None)
    }
    fn special_rule(&self, integrand: &Expr, x: &Expr, rule: Special, v: &[Expr]) -> Result<Rule> {
        let arity = match rule {
            Special::Erf | Special::FresnelC | Special::FresnelS => 3,
            _ => 2,
        };
        if v.len() != arity {
            return Err(Error::Type(format!(
                "special_function_rule: {} values for a rule of {arity}",
                v.len()
            )));
        }
        let (p, q) = (v[0].clone(), v[1].clone());
        let kind = match rule {
            Special::I(which) => Kind::I { which, a: p, b: q },
            Special::Erf => Kind::Erf {
                a: p,
                b: q,
                c: v[2].clone(),
            },
            Special::FresnelC => Kind::FresnelC {
                a: p,
                b: q,
                c: v[2].clone(),
            },
            Special::FresnelS => Kind::FresnelS {
                a: p,
                b: q,
                c: v[2].clone(),
            },
            Special::UpperGamma => Kind::UpperGamma { a: p, e: q },
            Special::Polylog => Kind::Polylog { a: p, b: q },
            Special::EllipticF => Kind::EllipticF { a: p, d: q },
            Special::EllipticE => Kind::EllipticE { a: p, d: q },
        };
        Ok(Rule::new(integrand, x, kind))
    }
    fn orthogonal_poly_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let Some(f) = func_of(integrand) else {
            return Ok(None);
        };
        let var_index = match f {
            Func::Jacobi => 3,
            Func::Gegenbauer | Func::AssocLaguerre => 2,
            Func::ChebyshevT
            | Func::ChebyshevU
            | Func::Legendre
            | Func::Hermite
            | Func::Laguerre => 1,
            _ => return Ok(None),
        };
        let args = integrand.args();
        if args[var_index] != *x || args[..var_index].iter().any(|v| super::super::has(v, x)) {
            return Ok(None);
        }
        let a = |i: usize| args[i].clone();
        let kind = match f {
            Func::Jacobi => Kind::Jacobi {
                n: a(0),
                a: a(1),
                b: a(2),
            },
            Func::Gegenbauer => Kind::Gegenbauer { n: a(0), a: a(1) },
            Func::AssocLaguerre => Kind::AssocLaguerre { n: a(0), a: a(1) },
            Func::ChebyshevT => Kind::ChebyshevT { n: a(0) },
            Func::ChebyshevU => Kind::ChebyshevU { n: a(0) },
            Func::Legendre => Kind::Legendre { n: a(0) },
            Func::Hermite => Kind::Hermite { n: a(0) },
            _ => Kind::Laguerre { n: a(0) },
        };
        Ok(Some(Rule::new(integrand, x, kind)))
    }
    fn heaviside_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let xs = std::slice::from_ref(x);
        let wm = self.mwild("m", xs)?;
        let wb = self.mwild("b", xs)?;
        let wg = self.mwild("g", &[])?;
        let h =
            self.mheaviside(&self.add_(vec![self.mul_(vec![wm.clone(), x.clone()]), wb.clone()]));
        let pat = self.mul_(vec![h, wg.clone()]);
        let Some(m) = self.pattern_match(integrand, &pat, false)? else {
            return Ok(None);
        };
        if m.0.is_empty() {
            return Ok(None);
        }
        let g = mget(&m, &wg).ok_or_else(|| Error::Key("g".into()))?;
        if g.is_zero() {
            return Ok(None);
        }
        // f = Heaviside(m*x + b)*g
        let substep = self.integral_steps(&g, x)?;
        let mm = mget(&m, &wm).ok_or_else(|| Error::Key("m".into()))?;
        let b = mget(&m, &wb).ok_or_else(|| Error::Key("b".into()))?;
        Ok(Some(Rule::new(
            integrand,
            x,
            Kind::Heaviside {
                harg: self.add_(vec![self.mul_(vec![mm.clone(), x.clone()]), b.clone()]),
                ibnd: self.neg_(&self.div_(&b, &mm)),
                substep: Box::new(substep),
            },
        )))
    }
    fn dirac_delta_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        if !is_func(integrand, Func::DiracDelta) {
            return Ok(None);
        }
        let args = integrand.args();
        let n = if args.len() == 1 {
            self.zero()
        } else {
            args[1].clone()
        };
        match int_value(&n) {
            Some(k) if !k.is_negative() => {}
            _ => return Ok(None),
        }
        let wa = self.mwild("a", std::slice::from_ref(x))?;
        let wb = self.mwild("b", &[x.clone(), self.zero()])?;
        let pat = self.add_(vec![wa.clone(), self.mul_(vec![wb.clone(), x.clone()])]);
        let Some(m) = self.pattern_match(&args[0], &pat, false)? else {
            return Ok(None);
        };
        if m.0.is_empty() {
            return Ok(None);
        }
        let a = mget(&m, &wa).ok_or_else(|| Error::Key("a".into()))?;
        let b = mget(&m, &wb).ok_or_else(|| Error::Key("b".into()))?;
        let generic_cond = self.mne(&b, &self.zero())?;
        let degenerate = if is_true(&generic_cond) {
            None
        } else {
            let d = self.func_(Func::DiracDelta, vec![a.clone(), n.clone()]);
            Some(Rule::new(&d, x, Kind::Constant))
        };
        let generic = Rule::new(integrand, x, Kind::DiracDelta { n, a, b });
        self.add_degenerate_step(&generic_cond, generic, degenerate)
            .map(Some)
    }
}

//! `power_rule`, `exp_rule` and `nested_pow_rule`, and
//! `_add_degenerate_step`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Expr, Func, Node, Special};

use super::super::rules::{Kind, Rule};
use super::super::shape::polynomial_candidate;
use super::super::steps::Step;
use super::super::util::{args, is_true};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualAlgebraicPowerContextInternal {
    /// `_add_degenerate_step(generic_cond, generic_step, degenerate_step)`.
    fn add_degenerate_step(
        &self,
        generic_cond: &Expr,
        generic_step: Rule,
        degenerate_step: Option<Rule>,
    ) -> Result<Rule>;
    /// `power_rule`.
    fn power_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `exp_rule`.
    fn mi_exp_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `_get_base_exp` of `nested_pow_rule`: `None` for SymPy's `NoMatch`.
    fn nested_base_exp(
        &self,
        e: &Expr,
        x: &Expr,
        pat: &(Expr, Expr, Expr),
        generic_cond: &mut Expr,
    ) -> Result<Option<(Expr, Expr)>>;
    /// The factors of `e.as_coeff_mul()` after the numeric coefficient.
    fn as_coeff_mul_terms_m(&self, e: &Expr) -> Vec<Expr>;
    /// `nested_pow_rule`: `(c*(a+b*x)**d)**e`.
    fn nested_pow_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
}

impl ManualAlgebraicPowerContextInternal for crate::Context {
    fn add_degenerate_step(
        &self,
        generic_cond: &Expr,
        generic_step: Rule,
        degenerate_step: Option<Rule>,
    ) -> Result<Rule> {
        let Some(degenerate) = degenerate_step else {
            return Ok(generic_step);
        };
        let mut subfunctions = match &generic_step.kind {
            Kind::Piecewise { subfunctions } => {
                let mut v = vec![];
                for (s, c) in subfunctions {
                    let both = self.mand(vec![c.clone(), generic_cond.clone()])?;
                    v.push((s.clone(), self.msimplify(&both)?));
                }
                v
            }
            _ => vec![(generic_step.clone(), generic_cond.clone())],
        };
        match degenerate.kind {
            Kind::Piecewise { subfunctions: d } => subfunctions.extend(d),
            _ => subfunctions.push((degenerate, self.strue())),
        }
        Ok(Rule {
            integrand: generic_step.integrand,
            variable: generic_step.variable,
            kind: Kind::Piecewise { subfunctions },
        })
    }
    fn power_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let (base, expt) = self.as_base_exp(integrand);
        if !self.mfs(&expt, x) && matches!(base.node(), Node::Symbol(_)) {
            if self
                .msimplify(&self.add_(vec![expt.clone(), self.one()]))?
                .is_zero()
            {
                return Ok(Some(Rule::new(integrand, x, Kind::Reciprocal { base })));
            }
            return Ok(Some(Rule::new(
                integrand,
                x,
                Kind::Power { base, exp: expt },
            )));
        }
        if !self.mfs(&base, x) && matches!(expt.node(), Node::Symbol(_)) {
            let rule = Rule::new(
                integrand,
                x,
                Kind::Exp {
                    base: base.clone(),
                    exp: expt,
                },
            );
            let lb = self.mf(Func::Log, &base);
            let z = ask(&lb, Fact::Zero);
            if z == Some(false) {
                return Ok(Some(rule));
            }
            let one_rule = Rule::new(&self.one(), x, Kind::Constant);
            if z == Some(true) {
                return Ok(Some(one_rule));
            }
            return Ok(Some(Rule::new(
                integrand,
                x,
                Kind::Piecewise {
                    subfunctions: vec![
                        (rule, self.mne(&lb, &self.zero())?),
                        (one_rule, self.strue()),
                    ],
                },
            )));
        }
        Ok(None)
    }
    fn mi_exp_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let arg = &integrand.args()[0];
        if !matches!(arg.node(), Node::Symbol(_)) {
            return Ok(None);
        }
        Ok(Some(Rule::new(
            integrand,
            x,
            Kind::Exp {
                base: self.special(Special::E),
                exp: arg.clone(),
            },
        )))
    }
    fn nested_base_exp(
        &self,
        e: &Expr,
        x: &Expr,
        pat: &(Expr, Expr, Expr),
        generic_cond: &mut Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        let (one, zero) = (self.one(), self.zero());
        if !self.mfree(e, x) {
            return Ok(Some((one, zero)));
        }
        match e.node() {
            Node::Mul(_) => {
                let terms = self.as_coeff_mul_terms_m(e);
                if terms.is_empty() {
                    return Ok(Some((one, zero)));
                }
                let mut results = vec![];
                for t in &terms {
                    match self.nested_base_exp(t, x, pat, generic_cond)? {
                        Some(r) => results.push(r),
                        None => return Ok(None),
                    }
                }
                let mut bases: Vec<Expr> = vec![];
                for (b, _) in &results {
                    if !bases.contains(b) && *b != one {
                        bases.push(b.clone());
                    }
                }
                if bases.len() == 1 {
                    let e = self.add_(results.into_iter().map(|(_, e)| e).collect());
                    return Ok(Some((bases.pop().unwrap(), e)));
                }
                Ok(None)
            }
            Node::Pow([b, ex]) => {
                if self.mfree(ex, x) {
                    return Ok(None);
                }
                let Some((base, sub)) = self.nested_base_exp(b, x, pat, generic_cond)? else {
                    return Ok(None);
                };
                Ok(Some((base, self.mul_(vec![sub, ex.clone()]))))
            }
            _ => {
                if !polynomial_candidate(e, x, 1) {
                    return Ok(None);
                }
                let (p, wa, wb) = pat;
                let Some(m) = self.pattern_match(e, p, false)? else {
                    return Ok(None);
                };
                if m.0.is_empty() {
                    return Ok(None);
                }
                let (a, b) = (self.mreq(&m, wa)?, self.mreq(&m, wb)?);
                *generic_cond = self.mne(&b, &self.zero())?;
                Ok(Some((self.add_(vec![x.clone(), self.div_(&a, &b)]), one)))
            }
        }
    }
    fn as_coeff_mul_terms_m(&self, e: &Expr) -> Vec<Expr> {
        let a = args(e);
        match a.first() {
            Some(c) if c.as_number().is_some() => a[1..].to_vec(),
            _ => a,
        }
    }
    fn nested_pow_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let wa = self.mwild("a", std::slice::from_ref(x))?;
        let wb = self.mwild("b", &[x.clone(), self.zero()])?;
        let pat = self.add_(vec![wa.clone(), self.mul_(vec![wb.clone(), x.clone()])]);
        let mut generic_cond = self.strue();
        let Some((base, e)) =
            self.nested_base_exp(integrand, x, &(pat, wa, wb), &mut generic_cond)?
        else {
            return Ok(None);
        };
        let degenerate = if is_true(&generic_cond) {
            None
        } else {
            // equivalent with subs(b, 0) but no need to find b
            Some(Rule::new(
                &self.msubs(integrand, x, &self.zero())?,
                x,
                Kind::Constant,
            ))
        };
        let generic = Rule::new(integrand, x, Kind::NestedPow { base, exp: e });
        self.add_degenerate_step(&generic_cond, generic, degenerate)
            .map(Some)
    }
}

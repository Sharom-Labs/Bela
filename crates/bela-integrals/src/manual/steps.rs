//! `integral_steps(integrand, symbol)`: the rule SymPy's strategies pick,
//! and `manualintegrate(f, var)`.
//!
//! The strategy combinators of `sympy.strategies` (`do_one`, `switch`,
//! `null_safe`, `condition`) become plain control flow here: a rule
//! "works" when it returns a [`Rule`] (even a `DontKnowRule`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};

use super::rules::{Kind, Rule};
use super::util::{func_of, is_inverse_trig, is_orthogonal_poly, is_trig};

/// What `key(integral)` returns: the class `switch` dispatches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    /// `Number`: the integrand is free of the variable.
    Number,
    Symbol,
    Trig,
    Ortho,
    Pow,
    Mul,
    Add,
    Exp,
    Log,
    InverseTrig,
    Derivative,
    Heaviside,
    DiracDelta,
    Other,
}

impl Key {
    /// `issubclass(key, (Mul, Pow))`.
    pub(crate) fn mul_or_pow(self) -> bool {
        matches!(self, Key::Mul | Key::Pow)
    }
}

/// An optional rule (SymPy's `None`).
pub(crate) type Step = Option<Rule>;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ManualStepsContext {
    /// `integral_steps(integrand, symbol)`.
    /// `integral_steps` called from outside: an evaluation error left over
    /// from an earlier computation is dropped first.
    fn integral_steps_entry(&self, integrand: &Expr, x: &Expr) -> Result<Rule>;
    /// `manualintegrate` called from outside (see
    /// [`Context::integral_steps_entry`]).
    fn manualintegrate_entry(&self, f: &Expr, var: &Expr) -> Result<Expr>;
    fn integral_steps(&self, integrand: &Expr, x: &Expr) -> Result<Rule>;
    /// `manualintegrate(f, var)`.
    fn manualintegrate(&self, f: &Expr, var: &Expr) -> Result<Expr>;
}

impl ManualStepsContext for crate::Context {
    fn integral_steps_entry(&self, integrand: &Expr, x: &Expr) -> Result<Rule> {
        let _ = crate::build::func::take_eval_error();
        self.integral_steps(integrand, x)
    }
    fn manualintegrate_entry(&self, f: &Expr, var: &Expr) -> Result<Expr> {
        let _ = crate::build::func::take_eval_error();
        self.check_all([f, var])?;
        self.manualintegrate(f, var)
    }
    fn integral_steps(&self, integrand: &Expr, x: &Expr) -> Result<Rule> {
        self.check_all([integrand, x])?;
        let key = self.manual_cache_key(integrand, x)?;
        if self.integral_cache_enter(&key) {
            // Stop this attempt, because it leads around in a loop
            return Ok(Rule::new(integrand, x, Kind::DontKnow));
        }
        let Some(step) = self.search_step() else {
            self.integral_cache_leave(&key);
            return Ok(Rule::new(integrand, x, Kind::DontKnow));
        };
        let steps = self.integral_steps_inner(integrand, x);
        drop(step);
        match steps {
            Ok(r) => {
                self.integral_cache_leave(&key);
                Ok(r)
            }
            Err(e) => {
                // SymPy leaves the key behind when a rule raises. Errors
                // bela raises where SymPy wouldn't don't.
                if matches!(e, Error::Unsupported(_)) {
                    self.integral_cache_leave(&key);
                }
                Err(e)
            }
        }
    }
    fn manualintegrate(&self, f: &Expr, var: &Expr) -> Result<Expr> {
        let result = self.manual_eval(&self.integral_steps(f, var)?)?;
        // Clear the cache of u-parts
        self.parts_u_clear();
        // If we got Piecewise with two parts, put generic first
        if let Node::Func(Func::Piecewise, args) = result.node()
            && args.len() == 2
        {
            let (c0, (e1, c1)) = (&args[0].args()[1], (&args[1].args()[0], &args[1].args()[1]));
            if let Node::Compound(Compound::Equality, ea) = c0.node()
                && super::util::is_true(c1)
            {
                let ne = self.mne(&ea[0], &ea[1])?;
                return self.mpiecewise(vec![
                    (e1.clone(), ne),
                    (args[0].args()[0].clone(), self.strue()),
                ]);
            }
        }
        Ok(result)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualStepsContextInternal {
    fn manual_key(&self, integrand: &Expr, x: &Expr) -> Key;
    fn integral_steps_inner(&self, integrand: &Expr, x: &Expr) -> Result<Rule>;
    /// The `switch(key, {...})` of `integral_steps`.
    fn manual_switch(&self, key: Key, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// The `alternatives(...)` of `integral_steps`: every rule that applies,
    /// as an `AlternativeRule` when there is more than one.
    fn manual_alternatives(&self, key: Key, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `rewriter(condition, rewrite)` once the condition holds: the
    /// rewritten integrand's steps, unless they are a `DontKnowRule`.
    fn manual_rewriter(&self, integrand: &Expr, x: &Expr, rewritten: Expr) -> Result<Step>;
    /// `partial_fractions_rule`.
    fn partial_fractions_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `cancel_rule`.
    fn cancel_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `distribute_expand_rule` (its integrand is a `Mul` or a `Pow`).
    fn distribute_expand_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `trig_expand_rule`: trigonometric functions of different
    /// arguments, expanded.
    fn trig_expand_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `add_rule`.
    fn add_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `mul_rule`: a constant times a function.
    fn mul_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step>;
    /// `derivative_rule`.
    fn derivative_rule(&self, integrand: &Expr, x: &Expr) -> Result<Rule>;
}

impl ManualStepsContextInternal for crate::Context {
    fn manual_key(&self, integrand: &Expr, x: &Expr) -> Key {
        if !self.mfs(integrand, x) {
            return Key::Number;
        }
        match integrand.node() {
            Node::Symbol(_) => Key::Symbol,
            Node::Pow(_) => Key::Pow,
            Node::Mul(_) => Key::Mul,
            Node::Add(_) => Key::Add,
            Node::Compound(Compound::Derivative, _) => Key::Derivative,
            _ if is_trig(integrand) => Key::Trig,
            _ if is_orthogonal_poly(integrand) => Key::Ortho,
            _ if is_inverse_trig(integrand) => Key::InverseTrig,
            _ => match func_of(integrand) {
                Some(Func::Exp) => Key::Exp,
                Some(Func::Log) => Key::Log,
                Some(Func::Heaviside) => Key::Heaviside,
                Some(Func::DiracDelta) => Key::DiracDelta,
                _ => Key::Other,
            },
        }
    }
    fn integral_steps_inner(&self, integrand: &Expr, x: &Expr) -> Result<Rule> {
        let key = self.manual_key(integrand, x);
        if let Some(r) = self.special_function_rule(integrand, x)? {
            return Ok(r);
        }
        if let Some(r) = self.manual_switch(key, integrand, x)? {
            return Ok(r);
        }
        if let Some(r) = self.mi_trig_rule(integrand, x)? {
            return Ok(r);
        }
        if let Some(r) = self.hyperbolic_rule(integrand, x)? {
            return Ok(r);
        }
        if let Some(r) = self.manual_alternatives(key, integrand, x)? {
            return Ok(r);
        }
        if key.mul_or_pow()
            && let Some(r) = self.nested_pow_rule(integrand, x)?
        {
            return Ok(r);
        }
        if let Some(r) = self.trig_substitution_rule(integrand, x)? {
            return Ok(r);
        }
        Ok(Rule::new(integrand, x, Kind::DontKnow))
    }
    fn manual_switch(&self, key: Key, integrand: &Expr, x: &Expr) -> Result<Step> {
        let first = |rules: &[&dyn Fn() -> Result<Step>]| -> Result<Step> {
            for r in rules {
                if let Some(s) = r()? {
                    return Ok(Some(s));
                }
            }
            Ok(None)
        };
        match key {
            Key::Pow => first(&[
                &|| self.power_rule(integrand, x),
                &|| self.inverse_trig_rule(integrand, x, true),
                &|| self.sqrt_linear_rule(integrand, x),
                &|| self.quadratic_denom_rule(integrand, x),
            ]),
            Key::Symbol => self.power_rule(integrand, x),
            Key::Exp => self.mi_exp_rule(integrand, x),
            Key::Add => self.add_rule(integrand, x),
            Key::Mul => first(&[
                &|| self.mul_rule(integrand, x),
                &|| self.trig_product_rule(integrand, x),
                &|| self.heaviside_rule(integrand, x),
                &|| self.quadratic_denom_rule(integrand, x),
                &|| self.sqrt_linear_rule(integrand, x),
                &|| self.sqrt_quadratic_rule(integrand, x, true),
            ]),
            Key::Derivative => self.derivative_rule(integrand, x).map(Some),
            Key::Trig => self.mi_trig_rule(integrand, x),
            Key::Heaviside => self.heaviside_rule(integrand, x),
            Key::DiracDelta => self.dirac_delta_rule(integrand, x),
            Key::Ortho => self.orthogonal_poly_rule(integrand, x),
            Key::Number => Ok(Some(Rule::new(integrand, x, Kind::Constant))),
            _ => Ok(None),
        }
    }
    fn manual_alternatives(&self, key: Key, integrand: &Expr, x: &Expr) -> Result<Step> {
        let mut alts: Vec<Rule> = vec![];
        let mut push = |r: Step| {
            if let Some(r) = r
                && !r.is_dont_know()
                && !alts.contains(&r)
            {
                alts.push(r);
            }
        };
        // rewrites_rule: `integrand.match(1/cos(symbol))` is an empty
        // dict (falsy) when it matches, so the rule never applies.
        push(self.substitution_rule(integrand, x)?);
        if key.mul_or_pow() {
            push(self.partial_fractions_rule(integrand, x)?);
            push(self.cancel_rule(integrand, x)?);
        }
        if matches!(key, Key::Mul | Key::Log | Key::InverseTrig) {
            push(self.parts_rule(integrand, x)?);
        }
        if key.mul_or_pow() {
            push(self.distribute_expand_rule(integrand, x)?);
        }
        push(self.trig_powers_products_rule(integrand, x)?);
        push(self.trig_expand_rule(integrand, x)?);
        Ok(match alts.len() {
            0 => None,
            1 => alts.pop(),
            _ => {
                let doable: Vec<Rule> = alts
                    .iter()
                    .filter(|r| !r.contains_dont_know())
                    .cloned()
                    .collect();
                let alternatives = if doable.is_empty() { alts } else { doable };
                Some(Rule::new(integrand, x, Kind::Alternative { alternatives }))
            }
        })
    }
    fn manual_rewriter(&self, integrand: &Expr, x: &Expr, rewritten: Expr) -> Result<Step> {
        if rewritten == *integrand {
            return Ok(None);
        }
        let substep = self.integral_steps(&rewritten, x)?;
        if substep.is_dont_know() {
            return Ok(None);
        }
        Ok(Some(Rule::new(
            integrand,
            x,
            Kind::Rewrite {
                rewritten,
                substep: Box::new(substep),
            },
        )))
    }
    fn partial_fractions_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        if !self.mis_ratfn(integrand, &[]) {
            return Ok(None);
        }
        let rewritten = self.apart(integrand, Some(x), false)?;
        self.manual_rewriter(integrand, x, rewritten)
    }
    fn cancel_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let rewritten = self.mcancel(integrand)?;
        self.manual_rewriter(integrand, x, rewritten)
    }
    fn distribute_expand_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let rewritten = self.expand(integrand)?;
        self.manual_rewriter(integrand, x, rewritten)
    }
    fn trig_expand_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let mut args: Vec<Expr> = vec![];
        for n in crate::traverse::post_order(std::slice::from_ref(integrand)) {
            if is_trig(&n) && !args.contains(&n.args()[0]) {
                args.push(n.args()[0].clone());
            }
        }
        if args.len() <= 1 {
            return Ok(None);
        }
        let hints = crate::build::expand::Hints {
            trig: true,
            ..Default::default()
        };
        let rewritten = self.expand_hints(integrand, &hints)?;
        self.manual_rewriter(integrand, x, rewritten)
    }
    fn add_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let mut substeps = vec![];
        for g in crate::order::ordered_terms_with(integrand, None) {
            substeps.push(self.integral_steps(&g, x)?);
        }
        Ok(Some(Rule::new(integrand, x, Kind::Add { substeps })))
    }
    fn mul_rule(&self, integrand: &Expr, x: &Expr) -> Result<Step> {
        let (coeff, f) = self.as_independent(integrand, std::slice::from_ref(x), None);
        if coeff.is_one() {
            return Ok(None);
        }
        let next = self.integral_steps(&f, x)?;
        Ok(Some(Rule::new(
            integrand,
            x,
            Kind::ConstantTimes {
                constant: coeff,
                other: f,
                substep: Box::new(next),
            },
        )))
    }
    fn derivative_rule(&self, integrand: &Expr, x: &Expr) -> Result<Rule> {
        let args = integrand.args();
        let fs = self.free_symbols(&args[0]);
        if fs.contains(x) {
            let vars: Vec<Expr> = args[1..].iter().map(|t| t.args()[0].clone()).collect();
            if vars.contains(x) {
                return Ok(Rule::new(integrand, x, Kind::Derivative));
            }
            return Ok(Rule::new(integrand, x, Kind::DontKnow));
        }
        Ok(Rule::new(integrand, x, Kind::Constant))
    }
}

//! `sympy/solvers/inequalities.py`: `solve_poly_inequality`,
//! `solve_rational_inequalities`, `reduce_rational_inequalities`,
//! `reduce_abs_inequality`, `solve_univariate_inequality`, `_pt`,
//! `_solve_inequality` and `reduce_inequalities`, with the parts of
//! `sympy/calculus/util.py` (`continuous_domain`, `periodicity`) and
//! `sympy/calculus/singularities.py` they use.
//!
//! What bela can't do as SymPy does is unsupported: periodic
//! inequalities (which need `function_range`), roots that need `CRootOf`,
//! and the solving of equations `solveset` handles other ways.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_false, is_interval, is_true, set_kind};
use crate::assume::{Fact, facts};
use crate::build::evalf::EvalfOptions;
pub use crate::build::inequality_types::RatItem;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::order::sympy_args;
use crate::traverse::post_order;

pub mod absolute;
pub mod rational;
pub mod reduction;
pub mod univariate;

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

pub use crate::error_text::filldedent;

/// The relational class of a SymPy `rel_op` string.
pub fn rel_kind(op: &str) -> Result<Compound> {
    Ok(match op {
        "==" | "eq" => Compound::Equality,
        "!=" | "<>" | "ne" => Compound::Unequality,
        "<" | "lt" => Compound::StrictLessThan,
        "<=" | "le" => Compound::LessThan,
        ">" | "gt" => Compound::StrictGreaterThan,
        ">=" | "ge" => Compound::GreaterThan,
        _ => {
            return Err(Error::InvalidArgument(format!(
                "Invalid relational operator symbol: '{op}'"
            )));
        }
    })
}

/// A relational's `rel_op`.
pub fn rel_op(k: Compound) -> &'static str {
    match k {
        Compound::Equality => "==",
        Compound::Unequality => "!=",
        Compound::StrictLessThan => "<",
        Compound::LessThan => "<=",
        Compound::StrictGreaterThan => ">",
        Compound::GreaterThan => ">=",
        _ => "",
    }
}

pub fn rel_parts(e: &Expr) -> Option<(Compound, Expr, Expr)> {
    match e.node() {
        Node::Compound(k, a) if k.is_relational() => Some((*k, a[0].clone(), a[1].clone())),
        _ => None,
    }
}

/// What vanishes at the poles of `sides`. A relation that holds wherever it
/// has a value, such as `tan(x)**2 >= 0`, doesn't hold there.
pub fn poles_of(c: &crate::Context, sides: &[Expr], symbol: &Expr) -> Result<Vec<Expr>> {
    let mut poles = c.strict_rational_poles(sides, symbol);
    if poles.is_empty() {
        for side in sides {
            for divisor in crate::undefined::divisors(c, side, symbol)?.0 {
                if !poles.contains(&divisor) {
                    poles.push(divisor);
                }
            }
        }
    }
    Ok(poles)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesContext {
    /// `Relational(a, b, rel)`.
    fn relational_op(&self, a: &Expr, b: &Expr, rel: &str) -> Result<Expr>;
    /// `continuous_domain(f, symbol, domain)` (`sympy.calculus.util`).
    fn sets_continuous_domain(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    fn sets_solve_inequality_(&self, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr>;
    fn reduce_rational_inequalities(
        &self,
        exprs: &[Vec<RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr>;
}

impl InequalitiesContext for crate::Context {
    fn relational_op(&self, a: &Expr, b: &Expr, rel: &str) -> Result<Expr> {
        crate::install();
        self.relational(rel_kind(rel)?, a, b)
    }
    fn sets_continuous_domain(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        crate::install();
        if self.set_is_subset(domain, &self.reals())? != Some(true) {
            return Err(Error::NotImplemented(filldedent(
                "Domain must be a subset of S.Reals.",
            )));
        }
        if let Some(result) = self.zero_power_continuous_domain(f, symbol, domain)? {
            return Ok(result);
        }
        let nodes = post_order(std::slice::from_ref(f));
        for n in &nodes {
            let ok = match n.node() {
                Node::Func(func, _) => {
                    if !has(n, symbol) {
                        continue;
                    }
                    use Func as F;
                    matches!(
                        func,
                        F::Exp
                            | F::Log
                            | F::Abs
                            // Min/Max use Func nodes here but are not
                            // Function subclasses in SymPy, so neither
                            // its validation nor constraint loop sees them.
                            | F::Min
                            | F::Max
                            | F::Frac
                            | F::Sin
                            | F::Cos
                            | F::Tan
                            | F::Cot
                            | F::Sec
                            | F::Csc
                            | F::Asin
                            | F::Acos
                            | F::Atan
                            | F::Acot
                            | F::Asec
                            | F::Acsc
                            | F::Sinh
                            | F::Cosh
                            | F::Tanh
                            | F::Coth
                            | F::Sech
                            | F::Csch
                            | F::Asinh
                            | F::Acosh
                            | F::Atanh
                            | F::Acoth
                            | F::Asech
                            | F::Acsch
                    )
                }
                Node::Apply(..) => !has(n, symbol),
                _ => true,
            };
            if !ok {
                return Err(Error::NotImplemented(filldedent(
                    "Unable to determine the domain of the given function.",
                )));
            }
        }
        let mut cont = domain.clone();
        let mut seen: Vec<Expr> = vec![];
        for n in &nodes {
            if seen.contains(n) {
                continue;
            }
            seen.push(n.clone());
            match n.node() {
                Node::Pow([b, ex]) if !matches!(b.node(), Node::Special(Special::E)) => {
                    let den = self.as_numer_denom(ex).1;
                    let rational = facts(ex).rational() == Some(true);
                    let odd = facts(&den).odd() == Some(true);
                    // `x**(1/3)` is the principal power, which is not real
                    // for x < 0. Only an integer power, or a constant
                    // factor, is real on the whole line.
                    if rational && odd && (den.is_one() || !has(b, symbol)) {
                        continue;
                    }
                    let ge = self.relational(Compound::GreaterThan, b, &self.zero())?;
                    let c = self.solve_univariate_inequality_full(
                        &ge,
                        symbol,
                        true,
                        &self.reals(),
                        false,
                    )?;
                    let cs = self.as_set(&c)?;
                    cont = self.set_intersection(vec![cs, cont], true)?;
                }
                // Unlike the supported-function validation above, SymPy's
                // constraint loop also visits functions independent of symbol.
                // A parameter-only log or inverse trig function can leave its
                // real-domain condition undecidable rather than unrestricted.
                Node::Func(func, a) => {
                    use Func as F;
                    let (one, m_one) = (self.one(), self.int(-1));
                    let zero = self.zero();
                    use Compound::{
                        GreaterThan as Ge, LessThan as Le, StrictGreaterThan as Gt,
                        StrictLessThan as Lt,
                    };
                    let (conds, union): (Vec<(Compound, Expr)>, bool) = match func {
                        F::Log => (vec![(Gt, zero)], false),
                        F::Asin | F::Acos => (vec![(Ge, m_one), (Le, one)], false),
                        F::Acosh => (vec![(Ge, one)], false),
                        F::Atanh => (vec![(Gt, m_one), (Lt, one)], false),
                        F::Asech => (vec![(Gt, zero), (Le, one)], false),
                        F::Asec | F::Acsc => (vec![(Le, m_one), (Ge, one)], true),
                        F::Acoth => (vec![(Lt, m_one), (Gt, one)], true),
                        F::Min
                        | F::Max
                        | F::Abs
                        | F::Exp
                        | F::Sin
                        | F::Cos
                        | F::Tan
                        | F::Cot
                        | F::Sec
                        | F::Csc
                        | F::Atan
                        | F::Sinh
                        | F::Cosh
                        | F::Tanh
                        | F::Coth
                        | F::Sech
                        | F::Csch
                        | F::Asinh
                        | F::Acsch => (vec![], false),
                        F::Frac => {
                            let r = self.function_range(&a[0], symbol, domain)?;
                            let r = self.set_intersection(
                                vec![r, self.set_singleton(Compound::Integers)],
                                true,
                            )?;
                            let discont = if self.set_is_finite_set(&r)? == Some(true) {
                                let mut d = self.empty_set();
                                for n in self.set_elements(&r)? {
                                    let e = self.sub(&a[0], &n)?;
                                    d = self.union2(&d, &self.solveset_real(&e, symbol)?)?;
                                }
                                d
                            } else {
                                let c = self
                                    .set_contains(&self.set_singleton(Compound::Integers), &a[0])?;
                                self.condition_set(symbol, &c, &cont)?
                            };
                            cont = self.set_complement(&cont, &discont, true)?;
                            continue;
                        }
                        F::Acot => {
                            // A step discontinuity at 0, which
                            // `singularities` does not report.
                            let z = self.solveset_real(&a[0], symbol)?;
                            cont = self.set_complement(&cont, &z, true)?;
                            continue;
                        }
                        // Unsupported functions depending on symbol were
                        // rejected above; independent ones add no constraints.
                        _ => continue,
                    };
                    let mut uset = self.empty_set();
                    for (op, b) in conds {
                        let r = self.relational(op, &a[0], &b)?;
                        let c = self.solve_univariate_inequality_full(
                            &r,
                            symbol,
                            true,
                            &self.reals(),
                            false,
                        )?;
                        let cs = self.as_set(&c)?;
                        if union {
                            uset = self.union2(&uset, &cs)?;
                        } else {
                            cont = self.set_intersection(vec![cs, cont], true)?;
                        }
                    }
                    if union {
                        cont = self.set_intersection(vec![uset, cont], true)?;
                    }
                }
                _ => {}
            }
        }
        let sings = self.singularities(f, symbol, domain)?;
        self.set_complement(&cont, &sings, true)
    }
    fn sets_solve_inequality_(&self, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        crate::install();
        crate::ext::polys::polys().solve_inequality(self, ie, s, linear)
    }
    fn reduce_rational_inequalities(
        &self,
        exprs: &[Vec<RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr> {
        crate::ext::polys::polys().reduce_rational_inequalities(self, exprs, gv, relational)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesContextInternal {
    /// `e.xreplace(map)`, with the errors of evaluation.
    fn xreplace_r(&self, e: &Expr, map: &ExprMap<Expr>) -> Result<Expr>;
}

impl InequalitiesContextInternal for crate::Context {
    fn xreplace_r(&self, e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
        if map.is_empty() {
            return Ok(e.clone());
        }
        let r = crate::subs::xreplace(std::slice::from_ref(e), map)?
            .pop()
            .expect("one");
        if let Some(err) = crate::build::take_deferred_error() {
            return Err(err);
        }
        Ok(r)
    }
}

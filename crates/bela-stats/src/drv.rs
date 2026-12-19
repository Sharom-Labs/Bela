//! Discrete probability spaces (`DiscretePSpace` and
//! `SingleDiscretePSpace` of `sympy/stats/drv.py`): expectations and
//! probabilities as sums of the mass function.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{StatsClass, class_of, not_implemented, random_symbols, rv_symbol};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

use StatsClass as C;

#[allow(dead_code)]
fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DrvContext {
    /// `DiscretePSpace.eval_prob(_domain)`.
    fn discrete_eval_prob(&self, ps: &Expr, domain: &Expr) -> Result<Option<Expr>>;
}

impl DrvContext for crate::Context {
    fn discrete_eval_prob(&self, ps: &Expr, domain: &Expr) -> Result<Option<Expr>> {
        let sym = self.pspace_symbols(ps)?[0].clone();
        match domain.node() {
            Node::Compound(Compound::Range, a) => {
                let n = self.symbol_with_facts("n", &[(Fact::Integer, true)])?;
                let (inf, sup, step) = (&a[0], &a[1], &a[2]);
                let summand = self.replace_expr(
                    &self.pspace_pdf(ps)?,
                    &sym,
                    &self.mul([n.clone(), step.clone()])?,
                )?;
                let lo = self.div(inf, step)?;
                let hi = self.sub(&self.div(sup, step)?, &self.one())?;
                let s = self.stats_summation(&summand, &self.tuple_(vec![n, lo, hi]))?;
                self.doit(&s).map(Some)
            }
            Node::Compound(Compound::FiniteSet, items) => {
                let pdf = self.lambda1(&sym, &self.pspace_pdf(ps)?)?;
                let mut total = self.zero();
                for x in items.iter() {
                    total = self.add([total, self.lambda_call1(&pdf, x)?])?;
                }
                Ok(Some(total))
            }
            Node::Compound(Compound::Union, parts) => {
                let mut total = self.zero();
                for p in parts.iter() {
                    match self.discrete_eval_prob(ps, p)? {
                        Some(v) => total = self.add([total, v])?,
                        None => {
                            return Err(Error::Type(
                                "unsupported operand type(s) for +: 'int' and 'NoneType'".into(),
                            ));
                        }
                    }
                }
                Ok(Some(total))
            }
            _ => Ok(None),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DrvContextInternal {
    /// `SingleDiscretePSpace.compute_expectation(expr, rvs, evaluate)`.
    fn single_disc_expectation(
        &self,
        ps: &Expr,
        expr: &Expr,
        rvs: Option<&[Expr]>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `DiscretePSpace.where(condition)`.
    fn disc_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `DiscretePSpace.probability(condition)`.
    fn disc_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `DiscretePSpace.conditional_space(condition)`.
    fn disc_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `Symbol(name, **assumptions)`.
    fn symbol_with_facts(&self, name: &str, given: &[(Fact, bool)]) -> Result<Expr>;
    /// `expr.replace(old, new)` for an atom `old`: an `xreplace`.
    fn replace_expr(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
}

impl DrvContextInternal for crate::Context {
    fn single_disc_expectation(
        &self,
        ps: &Expr,
        expr: &Expr,
        rvs: Option<&[Expr]>,
        evaluate: bool,
    ) -> Result<Expr> {
        let value = self.pspace_value(ps)?;
        let own = [value.clone()];
        let rvs = match rvs {
            Some(r) if !r.is_empty() => r,
            _ => &own,
        };
        if !rvs.contains(&value) {
            return Ok(expr.clone());
        }
        let expr = self.rv_to_symbols(expr, rvs)?;
        let x = rv_symbol(&value);
        match self.dist_expectation(&ps.args()[1], &expr, x, evaluate) {
            Err(Error::NotImplemented(_) | Error::Unsupported(_)) => {
                let set = self.pspace_set(ps)?;
                let f = self.mul([expr, self.pspace_pdf(ps)?])?;
                let lim = self.tuple_(vec![x.clone(), self.set_inf(&set)?, self.set_sup(&set)?]);
                self.limits_new(Compound::Sum, &f, &[lim], 1)
            }
            r => r,
        }
    }
    fn disc_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let rvs = random_symbols(condition);
        let syms = self.pspace_symbols(ps)?;
        if !rvs.iter().all(|r| syms.contains(rv_symbol(r))) {
            return Err(Error::Type("AssertionError".into()));
        }
        if rvs.len() > 1 {
            return Err(not_implemented(
                "Multivariate discrete random variables are not yet supported.",
            ));
        }
        let rv = rvs
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let cd = self.reduce_rational_inequalities_wrap(condition, rv)?;
        let set = self.domain_set(&self.pspace_domain(ps)?)?;
        let cd = self.set_intersection(vec![cd, set], true)?;
        self.stats_new(C::SingleDiscreteDomain, vec![rv_symbol(rv).clone(), cd])
    }
    fn disc_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let mut complement = false;
        let condition = match condition.node() {
            Node::Compound(Compound::Unequality, a) => {
                complement = true;
                self.relational(Compound::Equality, &a[0], &a[1])?
            }
            _ => condition.clone(),
        };
        let attempt = || -> Result<Option<Expr>> {
            let domain = self.disc_where(ps, &condition)?;
            let set = self.domain_set(&domain)?;
            if condition == self.boolean(false)
                || matches!(set.node(), Node::Compound(Compound::EmptySet, _))
            {
                return Ok(Some(self.zero()));
            }
            if condition == self.boolean(true)
                || set == self.domain_set(&self.pspace_domain(ps)?)?
            {
                return Ok(Some(self.one()));
            }
            self.discrete_eval_prob(ps, &set)
        };
        let prob = match attempt() {
            Ok(p) => p,
            Err(Error::NotImplemented(_)) => {
                let Node::Compound(k, a) = condition.node() else {
                    return Err(Error::Attribute(
                        "'BooleanAtom' object has no attribute 'lhs'".into(),
                    ));
                };
                let k = *k;
                let expr = self.sub(&a[0], &a[1])?;
                let dens = self.query_density_expr(&expr)?;
                let dens = if class_of(&dens).is_some_and(StatsClass::is_discrete_distribution) {
                    dens
                } else {
                    self.stats_new(C::DiscreteDistributionHandmade, vec![dens])?
                };
                let z = self.real_dummy("z");
                let space = self.stats_new(C::SingleDiscretePSpace, vec![z, dens])?;
                let v = self.pspace_value(&space)?;
                let c = self.relational(k, &v, &self.zero())?;
                Some(self.pspace_probability(&space, &c)?)
            }
            Err(e) => return Err(e),
        };
        let prob = match prob {
            Some(p) => p,
            None => self.stats_new(C::Probability, vec![condition.clone()])?,
        };
        if complement {
            return self.sub(&self.one(), &prob);
        }
        Ok(prob)
    }
    fn disc_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let syms = self.pspace_symbols(ps)?;
        let prob = self.pspace_probability(ps, condition)?;
        let pdf = self.div(&self.pspace_pdf(ps)?, &prob)?;
        let density = self.lambda_new(&self.tuple_(syms), &pdf)?;
        let values = self.pspace_values(ps)?;
        let condition = self.rv_to_symbols(condition, &values)?;
        let domain = self.stats_new(
            C::ConditionalDiscreteDomain,
            vec![self.pspace_domain(ps)?, condition],
        )?;
        self.stats_new(C::DiscretePSpace, vec![domain, density])
    }
    fn symbol_with_facts(&self, name: &str, given: &[(Fact, bool)]) -> Result<Expr> {
        self.symbol_with(name, given)
    }
    fn replace_expr(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.xreplace_map(e, &[(old.clone(), new.clone())])
    }
}

//! Probability spaces (`PSpace` and its subclasses): their properties,
//! and the queries dispatched on their class to the continuous
//! ([`super::crv`]), discrete ([`super::drv`]) and finite
//! ([`super::frv`]) implementations. The independent product of spaces
//! (`IndependentProductPSpace`) is here.
#[allow(unused_imports)]
use crate::prelude::*;

use super::query::Density;
use super::{
    StatsClass, class_of, not_implemented, random_symbols, rv_pspace, rv_symbol, value_error,
};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

use StatsClass as C;

fn class(ps: &Expr) -> Result<StatsClass> {
    class_of(ps).ok_or_else(|| Error::Type(format!("{ps} is not a probability space")))
}

fn attr_error(ps: &Expr, attr: &str) -> Error {
    match class(ps) {
        Ok(class) => Error::Attribute(format!(
            "'{}' object has no attribute '{attr}'",
            class.name()
        )),
        Err(error) => error,
    }
}

/// `S.Zero` or `S.One` of a probability given `cond_inv`.
pub(crate) fn zero_or_one(c: &Context, inv: bool) -> Expr {
    if inv { c.one() } else { c.zero() }
}

#[allow(dead_code)]
fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PspaceContext {
    /// `pspace.domain`.
    fn pspace_domain(&self, ps: &Expr) -> Result<Expr>;
    /// `pspace.symbols`, the items of the FiniteSet.
    fn pspace_symbols(&self, ps: &Expr) -> Result<Vec<Expr>>;
    /// `pspace.values`: the random symbols of the space.
    fn pspace_values(&self, ps: &Expr) -> Result<Vec<Expr>>;
    /// `pspace.value` of a single space.
    fn pspace_value(&self, ps: &Expr) -> Result<Expr>;
    /// `pspace.distribution`.
    fn pspace_distribution(&self, ps: &Expr) -> Result<Expr>;
    /// `pspace.is_Finite`.
    fn pspace_is_finite(&self, ps: &Expr) -> Option<bool>;
    /// `pspace.is_Continuous`.
    fn pspace_is_continuous(&self, ps: &Expr) -> Option<bool>;
    /// `pspace.is_Discrete`.
    fn pspace_is_discrete(&self, ps: &Expr) -> Option<bool>;
    /// `pspace.is_real`.
    fn pspace_is_real(&self, ps: &Expr) -> Option<bool>;
    /// `pspace.set` of a single continuous or discrete space.
    fn pspace_set(&self, ps: &Expr) -> Result<Expr>;
    /// `pspace.pdf`.
    fn pspace_pdf(&self, ps: &Expr) -> Result<Expr>;
    /// `pspace.compute_expectation(expr, rvs, evaluate)`.
    fn pspace_compute_expectation(
        &self,
        ps: &Expr,
        expr: &Expr,
        rvs: Option<&[Expr]>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `pspace.compute_density(expr)`.
    fn pspace_compute_density(&self, ps: &Expr, expr: &Expr) -> Result<Density>;
    /// `pspace.compute_cdf(expr)`.
    fn pspace_compute_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Density>;
    /// `compute_characteristic_function(expr)` (`cf`) or
    /// `compute_moment_generating_function(expr)`.
    fn pspace_compute_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr>;
    /// `pspace.compute_quantile(expr)`.
    fn pspace_compute_quantile(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `pspace.probability(condition)`.
    fn pspace_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `pspace.where(condition)`.
    fn pspace_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `pspace.conditional_space(condition)`.
    fn pspace_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
}

impl PspaceContext for crate::Context {
    fn pspace_domain(&self, ps: &Expr) -> Result<Expr> {
        let a = ps.args();
        match class(ps)? {
            C::SingleContinuousPSpace => self.stats_new(
                C::SingleContinuousDomain,
                vec![a[0].clone(), self.dist_set(&a[1])?],
            ),
            C::SingleDiscretePSpace => self.stats_new(
                C::SingleDiscreteDomain,
                vec![a[0].clone(), self.dist_set(&a[1])?],
            ),
            C::SingleFinitePSpace => self.stats_new(
                C::SingleFiniteDomain,
                vec![a[0].clone(), self.dist_set(&a[1])?],
            ),
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                let doms = a
                    .iter()
                    .map(|s| self.pspace_domain(s))
                    .collect::<Result<Vec<_>>>()?;
                let cls = if class(ps)? == C::ProductFinitePSpace {
                    C::ProductFiniteDomain
                } else {
                    C::ProductDomain
                };
                self.stats_new(cls, doms)
            }
            C::CompoundPSpace => {
                let new = self.compound_new_pspace(ps, false)?;
                self.pspace_domain(&new)
            }
            C::JointPSpace => self.joint_pspace_domain(ps),
            _ => a
                .first()
                .cloned()
                .ok_or_else(|| Error::Index("tuple index out of range".into())),
        }
    }
    fn pspace_symbols(&self, ps: &Expr) -> Result<Vec<Expr>> {
        match class(ps)? {
            c if c.is_single_pspace() => Ok(vec![ps.args()[0].clone()]),
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                let syms = self
                    .pspace_values(ps)?
                    .iter()
                    .map(|v| rv_symbol(v).clone())
                    .collect();
                Ok(self.finite_set(syms, true)?.args().to_vec())
            }
            _ => self.domain_symbols(&self.pspace_domain(ps)?),
        }
    }
    fn pspace_values(&self, ps: &Expr) -> Result<Vec<Expr>> {
        match class(ps)? {
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                let mut out: Vec<Expr> = vec![];
                for s in ps.args() {
                    for v in self.pspace_values(s)? {
                        if !out.contains(&v) {
                            out.push(v);
                        }
                    }
                }
                Ok(out)
            }
            _ => self
                .pspace_symbols(ps)?
                .into_iter()
                .map(|s| self.stats_new(C::RandomSymbol, vec![s, ps.clone()]))
                .collect(),
        }
    }
    fn pspace_value(&self, ps: &Expr) -> Result<Expr> {
        let c = match class(ps)? {
            c if c.is_single_pspace() || c == C::CompoundPSpace => C::RandomSymbol,
            C::JointPSpace => C::JointRandomSymbol,
            _ => return Err(attr_error(ps, "value")),
        };
        self.stats_new(c, vec![ps.args()[0].clone(), ps.clone()])
    }
    fn pspace_distribution(&self, ps: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::StochasticPSpace => Ok(ps.args()[2].clone()),
            c if c.is_single_pspace()
                || matches!(c, C::JointPSpace | C::CompoundPSpace | C::MatrixPSpace) =>
            {
                Ok(ps.args()[1].clone())
            }
            _ => Err(attr_error(ps, "distribution")),
        }
    }
    fn pspace_is_finite(&self, ps: &Expr) -> Option<bool> {
        if class_of(ps) == Some(C::CompoundPSpace) {
            return Some(self.compound_kind(&ps.args()[1]).2);
        }
        class_of(ps)
            .is_some_and(StatsClass::is_finite_pspace)
            .then_some(true)
    }
    fn pspace_is_continuous(&self, ps: &Expr) -> Option<bool> {
        if class_of(ps) == Some(C::CompoundPSpace) {
            return Some(self.compound_kind(&ps.args()[1]).0);
        }
        class_of(ps)
            .is_some_and(StatsClass::is_continuous_pspace)
            .then_some(true)
    }
    fn pspace_is_discrete(&self, ps: &Expr) -> Option<bool> {
        if class_of(ps) == Some(C::CompoundPSpace) {
            return Some(self.compound_kind(&ps.args()[1]).1);
        }
        class_of(ps)
            .is_some_and(StatsClass::is_discrete_pspace)
            .then_some(true)
    }
    fn pspace_is_real(&self, ps: &Expr) -> Option<bool> {
        class_of(ps)
            .is_some_and(|class| class.is_continuous_pspace() || class.is_discrete_pspace())
            .then_some(true)
    }
    fn pspace_set(&self, ps: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace | C::SingleDiscretePSpace | C::CompoundPSpace => {
                self.dist_set(&ps.args()[1])
            }
            C::JointPSpace => self.domain_set(&self.pspace_domain(ps)?),
            _ => Err(attr_error(ps, "set")),
        }
    }
    fn pspace_pdf(&self, ps: &Expr) -> Result<Expr> {
        match class(ps)? {
            c if c.is_continuous_pspace() || c.is_discrete_pspace() => {
                let syms = self.pspace_symbols(ps)?;
                self.call_density(&self.pspace_density(ps)?, &syms)
            }
            C::SinglePSpace | C::SingleFinitePSpace | C::CompoundPSpace => {
                self.dist_pdf(&ps.args()[1], &ps.args()[0])
            }
            C::JointPSpace => self.joint_pspace_pdf(ps),
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                let pdfs = ps
                    .args()
                    .iter()
                    .map(|s| self.pspace_pdf(s))
                    .collect::<Result<Vec<_>>>()?;
                let p = self.mul(pdfs)?;
                let mut r = p;
                for v in self.pspace_values(ps)? {
                    r = self.subs(&r, &v, rv_symbol(&v))?;
                }
                Ok(r)
            }
            _ => Err(attr_error(ps, "pdf")),
        }
    }
    fn pspace_compute_expectation(
        &self,
        ps: &Expr,
        expr: &Expr,
        rvs: Option<&[Expr]>,
        evaluate: bool,
    ) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace => self.single_cont_expectation(ps, expr, rvs, evaluate),
            C::ContinuousPSpace => self.cont_expectation(ps, expr, rvs),
            C::SingleDiscretePSpace => self.single_disc_expectation(ps, expr, rvs, evaluate),
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return self.symbolic_finite_expectation(ps, expr);
                }
                let expr = self.rv_subs(expr, rvs)?;
                let s = self.finite_space(ps)?;
                self.finite_compute_expectation(&s, &expr, rvs)
            }
            C::FinitePSpace => {
                let s = self.finite_space(ps)?;
                let all;
                let rvs = match rvs {
                    Some(r) if !r.is_empty() => r,
                    _ => {
                        all = self.pspace_values(ps)?;
                        &all
                    }
                };
                self.finite_compute_expectation(&s, expr, Some(rvs))
            }
            C::IndependentProductPSpace | C::ProductFinitePSpace => {
                let rvs: Vec<Expr> = match rvs {
                    Some(r) if !r.is_empty() => r.to_vec(),
                    _ => self.pspace_values(ps)?,
                };
                let mut expr = expr.clone();
                for space in ps.args() {
                    let vals = self.pspace_values(space)?;
                    let sub: Vec<Expr> = rvs.iter().filter(|r| vals.contains(r)).cloned().collect();
                    expr = self.pspace_compute_expectation(space, &expr, Some(&sub), false)?;
                }
                if evaluate {
                    return self.doit(&expr);
                }
                Ok(expr)
            }
            C::CompoundPSpace => self.compound_expectation(ps, expr, evaluate),
            C::JointPSpace => self.joint_expectation(ps, expr, rvs),
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_compute_density(&self, ps: &Expr, expr: &Expr) -> Result<Density> {
        match class(ps)? {
            C::MatrixPSpace => {
                if class_of(expr) != Some(C::RandomMatrixSymbol) {
                    return Err(not_implemented(
                        "Currently, no algorithm has been implemented to handle general expressions containing multiple matrix distributions.",
                    ));
                }
                self.dist_pdf(&ps.args()[1], expr).map(Density::Expr)
            }
            C::SingleContinuousPSpace => self.single_cont_density(ps, expr).map(Density::Expr),
            C::ContinuousPSpace => self.cont_density(ps, expr).map(Density::Expr),
            C::SingleDiscretePSpace => {
                if *expr == self.pspace_value(ps)? {
                    return Ok(Density::Expr(ps.args()[1].clone()));
                }
                Err(not_implemented(""))
            }
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return self.symbolic_finite_density(ps, expr).map(Density::Expr);
                }
                let s = self.finite_space(ps)?;
                let expr = self.rv_subs(expr, Some(&self.pspace_values(ps)?))?;
                self.finite_compute_density(ps, &s, &expr)
                    .map(Density::Finite)
            }
            C::FinitePSpace | C::ProductFinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_compute_density(ps, &s, expr)
                    .map(Density::Finite)
            }
            C::IndependentProductPSpace => self.product_density(ps, expr, true).map(Density::Expr),
            C::CompoundPSpace => self.compound_density(ps, expr, true),
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_compute_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Density> {
        match class(ps)? {
            C::SingleContinuousPSpace => self.single_cont_cdf(ps, expr).map(Density::Expr),
            C::ContinuousPSpace => self.cont_cdf(ps, expr).map(Density::Expr),
            C::SingleDiscretePSpace => {
                if *expr == self.pspace_value(ps)? {
                    let x = self.real_dummy("x");
                    let c = self.dist_cdf(&ps.args()[1], &x)?;
                    return self.lambda1(&x, &c).map(Density::Expr);
                }
                Err(not_implemented(""))
            }
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return self.symbolic_finite_cdf(ps, expr).map(Density::Expr);
                }
                let s = self.finite_space(ps)?;
                let expr = self.rv_subs(expr, Some(&self.pspace_values(ps)?))?;
                self.finite_compute_cdf(ps, &s, &expr).map(Density::Finite)
            }
            C::FinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_compute_cdf(ps, &s, expr).map(Density::Finite)
            }
            C::IndependentProductPSpace | C::ProductFinitePSpace => Err(value_error(
                "CDF not well defined on multivariate expressions",
            )),
            C::CompoundPSpace => self.compound_cdf(ps, expr),
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_compute_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace | C::SingleDiscretePSpace
                if *expr == self.pspace_value(ps)? =>
            {
                let t = self.real_dummy("t");
                let d = &ps.args()[1];
                let r = if cf {
                    self.dist_characteristic_function(d, &t)?
                } else {
                    self.dist_moment_generating_function(d, &t)?
                };
                self.lambda1(&t, &r)
            }
            C::SingleContinuousPSpace | C::ContinuousPSpace => self.cont_transform(ps, expr, cf),
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return self.symbolic_finite_transform(ps, expr, cf);
                }
                let s = self.finite_space(ps)?;
                let expr = self.rv_subs(expr, Some(&self.pspace_values(ps)?))?;
                self.finite_compute_transform(ps, &s, &expr, cf)
            }
            C::FinitePSpace | C::ProductFinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_compute_transform(ps, &s, expr, cf)
            }
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_compute_quantile(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace | C::SingleDiscretePSpace
                if *expr == self.pspace_value(ps)? =>
            {
                let p = self.real_dummy("p");
                let q = self.dist_quantile(&ps.args()[1], &p)?;
                self.lambda1(&p, &q)
            }
            C::SingleContinuousPSpace | C::ContinuousPSpace => self.cont_quantile(ps, expr),
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return Err(not_implemented(
                        "Computing quantile for random variables with symbolic dimension because the bounds of searching the required value is undetermined.",
                    ));
                }
                let s = self.finite_space(ps)?;
                let expr = self.rv_subs(expr, Some(&self.pspace_values(ps)?))?;
                self.finite_compute_quantile(ps, &s, &expr)
            }
            C::FinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_compute_quantile(ps, &s, expr)
            }
            C::IndependentProductPSpace | C::ProductFinitePSpace => Err(value_error(
                "CDF not well defined on multivariate expressions",
            )),
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace => match self.extremum_condition(condition)? {
                Some(condition) => match condition.node() {
                    Node::Special(Special::True) => Ok(self.one()),
                    Node::Special(Special::False) => Ok(self.zero()),
                    _ => self.cont_probability(ps, &condition),
                },
                None => self.cont_probability(ps, condition),
            },
            C::ContinuousPSpace => self.cont_probability(ps, condition),
            C::SingleDiscretePSpace | C::DiscretePSpace => self.disc_probability(ps, condition),
            C::SingleFinitePSpace => {
                if self.finite_is_symbolic(&ps.args()[1]) {
                    return Err(not_implemented(
                        "Currently, probability queries are not supported for random variables with symbolic sized distributions.",
                    ));
                }
                let cond = self.rv_subs(condition, None)?;
                let s = self.finite_space(ps)?;
                self.finite_probability(ps, &s, &cond)
            }
            C::FinitePSpace | C::ProductFinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_probability(ps, &s, condition)
            }
            C::IndependentProductPSpace => self.product_probability(ps, condition),
            C::CompoundPSpace => self.compound_probability(ps, condition),
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace | C::ContinuousPSpace => self.cont_where(ps, condition),
            C::SingleDiscretePSpace | C::DiscretePSpace => self.disc_where(ps, condition),
            c if c.is_finite_pspace() => {
                let syms = self.pspace_symbols(ps)?;
                if !random_symbols(condition)
                    .iter()
                    .all(|r| syms.contains(rv_symbol(r)))
                {
                    return Err(Error::Type("AssertionError".into()));
                }
                let dom = self.pspace_domain(ps)?;
                self.stats_new(C::ConditionalFiniteDomain, vec![dom, condition.clone()])
            }
            _ => Err(not_implemented("")),
        }
    }
    fn pspace_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        match class(ps)? {
            C::SingleContinuousPSpace | C::ContinuousPSpace => {
                self.cont_conditional_space(ps, condition)
            }
            C::SingleDiscretePSpace | C::DiscretePSpace => {
                self.disc_conditional_space(ps, condition)
            }
            C::SingleFinitePSpace => {
                let cond = condition.clone();
                let s = self.finite_space(ps)?;
                let domain = self.pspace_where(ps, &cond)?;
                let _ = domain;
                self.finite_conditional_space(ps, &s, &cond)
            }
            C::FinitePSpace | C::ProductFinitePSpace => {
                let s = self.finite_space(ps)?;
                self.finite_conditional_space(ps, &s, condition)
            }
            C::IndependentProductPSpace => self.product_conditional_space(ps, condition),
            C::CompoundPSpace => self.compound_conditional_space(ps, condition),
            _ => Err(not_implemented("")),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PspaceContextInternal {
    /// `pspace.density` (the second argument).
    fn pspace_density(&self, ps: &Expr) -> Result<Expr>;
    /// `IndependentProductPSpace.compute_density(expr)`.
    fn product_density(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Expr>;
    /// The probability that all conditions of a group hold that shares random
    /// variables.
    fn joint_condition_probability(&self, ps: &Expr, group: Vec<Expr>) -> Result<Expr>;
    /// Inequalities that all bound the same expression (or its negative):
    /// `(X - Y < 1/2) & (Y - X < 1/2)`.
    fn bounds_of_one_expression(&self, group: &[Expr]) -> Result<Option<(Expr, Vec<Bound>)>>;
    /// The probability that `expr` satisfies all bounds, from its density.
    fn expression_probability(&self, ps: &Expr, expr: &Expr, bounds: &[Bound]) -> Result<Expr>;
    /// The density at `z` of the largest (smallest) of independent
    /// continuous variables, `None` if `expr` isn't of this kind.
    fn extremum_density(&self, expr: &Expr, z: &Expr) -> Result<Option<Expr>>;
    /// An inequality with `Max` or `Min` on one side as the conditions on
    /// its arguments: `Max(a, b) < c` is `(a < c) & (b < c)`, and
    /// `Max(a, b) > c` is `(a > c) | (b > c)`. `Abs(a)` is `Max(a, -a)`,
    /// and an even power is bounded as `Abs(a)` is.
    fn extremum_condition(&self, condition: &Expr) -> Result<Option<Expr>>;
    /// `IndependentProductPSpace.probability(condition)`.
    fn product_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `IndependentProductPSpace.conditional_space(condition)`.
    fn product_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
}

impl PspaceContextInternal for crate::Context {
    fn pspace_density(&self, ps: &Expr) -> Result<Expr> {
        ps.args()
            .get(1)
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))
    }
    fn product_density(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Expr> {
        let rvs = random_symbols(expr);
        let continuous = rvs
            .iter()
            .any(|rv| self.pspace_is_continuous(rv_pspace(rv)) == Some(true));
        let (z, e) = if continuous {
            let z = self.real_dummy("z");
            if evaluate && let Some(law) = super::transformed::normal_combination(self, expr)? {
                return self.lambda1(&z, &self.call_density(&law, std::slice::from_ref(&z))?);
            }
            if evaluate {
                if let Some(density) = self.extremum_density(expr, &z)? {
                    return self.lambda1(&z, &density);
                }
                if contains_extremum(expr) {
                    // The equation `expr = z` isn't solved for a variable
                    // inside of Max and Min, and its solutions would be lost.
                    return Err(extremum_refusal());
                }
            }
            let d = self.func(Func::DiracDelta, &[self.sub(expr, &z)?])?;
            (
                z.clone(),
                self.pspace_compute_expectation(ps, &d, None, false)?,
            )
        } else {
            let z = self.stats_dummy("z", &[(Fact::Integer, true)]);
            let d = self.func(Func::KroneckerDelta, &[expr.clone(), z.clone()])?;
            (
                z.clone(),
                self.pspace_compute_expectation(ps, &d, None, false)?,
            )
        };
        self.lambda1(&z, &e)
    }
    fn joint_condition_probability(&self, ps: &Expr, group: Vec<Expr>) -> Result<Expr> {
        if let [condition] = &group[..] {
            return self.product_probability(ps, condition);
        }
        let mut spaces: Vec<Expr> = group
            .iter()
            .flat_map(random_symbols)
            .map(|v| rv_pspace(&v).clone())
            .collect();
        spaces.dedup();
        match &spaces[..] {
            [space] if class(space)?.is_single_pspace() => {
                let condition = self.and_or(true, group)?;
                self.pspace_probability(space, &condition)
            }
            _ => match self.bounds_of_one_expression(&group)? {
                Some((expr, bounds)) => self.expression_probability(ps, &expr, &bounds),
                None => Err(not_implemented(
                    "the probability of several conditions on the same random variables",
                )),
            },
        }
    }
    fn bounds_of_one_expression(&self, group: &[Expr]) -> Result<Option<(Expr, Vec<Bound>)>> {
        let mut common: Option<Expr> = None;
        let mut bounds = vec![];
        for condition in group {
            let Node::Compound(
                relation @ (Compound::LessThan
                | Compound::StrictLessThan
                | Compound::GreaterThan
                | Compound::StrictGreaterThan),
                sides,
            ) = condition.node()
            else {
                return Ok(None);
            };
            let difference = self.expand(&self.sub(&sides[0], &sides[1])?)?;
            let (random, fixed): (Vec<_>, Vec<_>) = self
                .make_add_args(&difference)
                .into_iter()
                .partition(|term| !random_symbols(term).is_empty());
            let (random, fixed) = (self.add(random)?, self.add(fixed)?);
            let expr = common.get_or_insert_with(|| random.clone());
            if random == *expr {
                bounds.push((*relation, true, self.neg(&fixed)?));
            } else if random == self.expand(&self.neg(expr)?)? {
                bounds.push((*relation, false, fixed));
            } else {
                return Ok(None);
            }
        }
        Ok(common.map(|expr| (expr, bounds)))
    }
    fn expression_probability(&self, ps: &Expr, expr: &Expr, bounds: &[Bound]) -> Result<Expr> {
        let density = self.product_density(ps, expr, true)?;
        let continuous = random_symbols(expr)
            .iter()
            .any(|rv| self.pspace_is_continuous(rv_pspace(rv)) == Some(true));
        let (law, space, z) = if continuous {
            (
                C::ContinuousDistributionHandmade,
                C::SingleContinuousPSpace,
                self.real_dummy("z"),
            )
        } else {
            (
                C::DiscreteDistributionHandmade,
                C::SingleDiscretePSpace,
                self.stats_dummy("z", &[(Fact::Integer, true)]),
            )
        };
        let law = self.stats_new(law, vec![density])?;
        let space = self.stats_new(space, vec![z, law])?;
        let value = self.pspace_value(&space)?;
        let conditions = bounds
            .iter()
            .map(|(relation, left, bound)| {
                if *left {
                    self.relational(*relation, &value, bound)
                } else {
                    self.relational(*relation, bound, &value)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let condition = self.and_or(true, conditions)?;
        match condition.node() {
            Node::Special(Special::True) => Ok(self.one()),
            Node::Special(Special::False) => Ok(self.zero()),
            _ => self.pspace_probability(&space, &condition),
        }
    }
    fn extremum_density(&self, expr: &Expr, z: &Expr) -> Result<Option<Expr>> {
        let Node::Func(kind @ (Func::Max | Func::Min), items) = expr.node() else {
            return Ok(None);
        };
        let mut spaces: Vec<&Expr> = vec![];
        for item in items.iter() {
            let variables = random_symbols(item);
            let [variable] = &variables[..] else {
                return Ok(None);
            };
            if variable != item {
                return Ok(None);
            }
            let space = rv_pspace(item);
            if class(space)? != C::SingleContinuousPSpace || spaces.contains(&space) {
                return Ok(None);
            }
            spaces.push(space);
        }
        // The derivative of the product of the distribution functions, or
        // of the survival functions.
        let mut densities = vec![];
        let mut weights = vec![];
        for space in spaces {
            let law = &space.args()[1];
            let mut density = self.dist_pdf(law, z)?;
            if !matches!(density.node(), Node::Func(Func::Piecewise, _)) {
                // The formula holds on the support only.
                let set = self.dist_set(law)?;
                let (left, right) = (self.set_inf(&set)?, self.set_sup(&set)?);
                let mut within = vec![];
                if left != self.special(Special::NegativeInfinity) {
                    within.push(self.relational(Compound::GreaterThan, z, &left)?);
                }
                if right != self.special(Special::Infinity) {
                    within.push(self.relational(Compound::LessThan, z, &right)?);
                }
                if !within.is_empty() {
                    let within = self.and_or(true, within)?;
                    density = self.piecewise_new(
                        vec![(density, within), (self.zero(), self.boolean(true))],
                        true,
                    )?;
                }
            }
            densities.push(density);
            let below = self.dist_cdf(law, z)?;
            weights.push(if *kind == Func::Max {
                below
            } else {
                self.sub(&self.one(), &below)?
            });
        }
        let mut terms = vec![];
        for (i, density) in densities.iter().enumerate() {
            let mut factors = vec![density.clone()];
            factors.extend(
                weights
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, w)| w.clone()),
            );
            terms.push(self.mul(factors)?);
        }
        self.add(terms).map(Some)
    }
    fn extremum_condition(&self, condition: &Expr) -> Result<Option<Expr>> {
        let Node::Compound(
            relation @ (Compound::LessThan
            | Compound::StrictLessThan
            | Compound::GreaterThan
            | Compound::StrictGreaterThan),
            sides,
        ) = condition.node()
        else {
            return Ok(None);
        };
        let upper = matches!(relation, Compound::LessThan | Compound::StrictLessThan);
        for (side, left) in [(&sides[0], true), (&sides[1], false)] {
            let other = &sides[usize::from(left)];
            if let Node::Pow([base, power]) = side.node()
                && crate::assume::facts(power).even() == Some(true)
                && crate::assume::facts(power).positive() == Some(true)
                && crate::assume::facts(other).nonnegative() == Some(true)
                && random_symbols(side).len() > 1
                && random_symbols(other).is_empty()
            {
                // `u**2 < c` is `Abs(u) < sqrt(c)`.
                let size = self.func(Func::Abs, std::slice::from_ref(base))?;
                let bound = self.pow(other, &self.div(&self.one(), power)?)?;
                let condition = if left {
                    self.relational(*relation, &size, &bound)
                } else {
                    self.relational(*relation, &bound, &size)
                }?;
                return self.extremum_condition(&condition);
            }
            let Node::Func(kind @ (Func::Max | Func::Min | Func::Abs), items) = side.node() else {
                continue;
            };
            if random_symbols(side).is_empty() {
                continue;
            }
            let (kind, items) = if *kind == Func::Abs {
                if crate::assume::facts(&items[0]).real() != Some(true) {
                    continue;
                }
                let both = vec![items[0].clone(), self.neg(&items[0])?];
                (&Func::Max, both)
            } else {
                (kind, items.to_vec())
            };
            let conditions = items
                .iter()
                .map(|item| {
                    if left {
                        self.relational(*relation, item, &sides[1])
                    } else {
                        self.relational(*relation, &sides[0], item)
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            // All of them have to hold for the largest below a bound and
            // for the smallest above one.
            let all = (*kind == Func::Max) == (upper == left);
            return self.and_or(all, conditions).map(Some);
        }
        Ok(None)
    }
    fn product_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        if let Some(condition) = self.extremum_condition(condition)? {
            // A constant argument can decide the condition.
            return match condition.node() {
                Node::Special(Special::True) => Ok(self.one()),
                Node::Special(Special::False) => Ok(self.zero()),
                _ => self.product_probability(ps, &condition),
            };
        }
        let mut cond_inv = false;
        let condition = match condition.node() {
            Node::Compound(Compound::Unequality, a) => {
                cond_inv = true;
                self.relational(Compound::Equality, &a[0], &a[1])?
            }
            Node::Compound(Compound::And, a) => {
                let ps_ = independent_groups(a)
                    .into_iter()
                    .map(|group| self.joint_condition_probability(ps, group))
                    .collect::<Result<Vec<_>>>()?;
                return self.mul(ps_);
            }
            Node::Compound(Compound::Or, a) => {
                // None of them holds in the other cases.
                let none = a.iter().map(|c| self.not(c)).collect::<Result<Vec<_>>>()?;
                let none = self.and_or(true, none)?;
                let none = self.product_probability(ps, &none)?;
                return self.sub(&self.one(), &none);
            }
            _ => condition.clone(),
        };
        let Node::Compound(k, a) = condition.node() else {
            return Err(Error::Attribute(
                "'BooleanAtom' object has no attribute 'lhs'".into(),
            ));
        };
        let k = *k;
        let expr = self.sub(&a[0], &a[1])?;
        let rvs = random_symbols(&expr);
        if rvs
            .iter()
            .any(|rv| self.pspace_is_continuous(rv_pspace(rv)) == Some(true))
        {
            let values = self.pspace_values(ps)?;
            if values.contains(&expr) {
                // Marginalize all other random symbols out of the density.
                let others: Vec<Expr> = values
                    .iter()
                    .filter(|v| **v != expr)
                    .map(|v| rv_symbol(v).clone())
                    .collect();
                let dom = self.pspace_domain(ps)?;
                let pdf = self.pspace_pdf(ps)?;
                let pdf = self.domain_compute_expectation(&dom, &pdf, Some(&others))?;
                return self.lambda1(rv_symbol(&expr), &pdf);
            }
        }
        let result = self.expression_probability(ps, &expr, &[(k, true, self.zero())])?;
        if cond_inv {
            return self.sub(&self.one(), &result);
        }
        Ok(result)
    }
    fn product_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let rvs = random_symbols(condition);
        let values = self.pspace_values(ps)?;
        let condition = self.rv_to_symbols(condition, &values)?;
        let pspaces: Vec<Expr> = rvs.iter().map(|rv| rv_pspace(rv).clone()).collect();
        let (space, domain) = if pspaces
            .iter()
            .any(|p| self.pspace_is_continuous(p) == Some(true))
        {
            let dom = self.stats_new(
                C::ConditionalContinuousDomain,
                vec![self.pspace_domain(ps)?, condition.clone()],
            )?;
            (C::ContinuousPSpace, dom)
        } else if pspaces
            .iter()
            .any(|p| self.pspace_is_discrete(p) == Some(true))
        {
            let dom = self.stats_new(
                C::ConditionalDiscreteDomain,
                vec![self.pspace_domain(ps)?, condition.clone()],
            )?;
            (C::DiscretePSpace, dom)
        } else if pspaces
            .iter()
            .all(|p| self.pspace_is_finite(p) == Some(true))
        {
            let s = self.finite_space(ps)?;
            return self.finite_conditional_space(ps, &s, &condition);
        } else {
            return Err(Error::Type(
                "local variable 'space' referenced before assignment".into(),
            ));
        };
        let syms = self.pspace_symbols(ps)?;
        let replacement: Vec<(Expr, Expr)> = syms
            .iter()
            .map(|s| (s.clone(), self.stats_dummy(&crate::display::to_str(s), &[])))
            .collect();
        let pdf = self.pspace_pdf(ps)?;
        let norm = self.domain_compute_expectation(&domain, &pdf, None)?;
        let pdf = self.div(&pdf, &self.xreplace_map(&norm, &replacement)?)?;
        let sig = self.tuple_(self.domain_symbols(&domain)?);
        let density = self.lambda_new(&sig, &pdf)?;
        self.stats_new(space, vec![domain, density])
    }
}

/// A bound of an expression: the relation, whether the expression is on its
/// left side, and the other side.
type Bound = (Compound, bool, Expr);

pub(crate) fn extremum_refusal() -> Error {
    not_implemented("the density of an expression with Max or Min of random variables")
}

/// Whether random variables occur inside of a `Max` or `Min`.
pub(crate) fn contains_extremum(expr: &Expr) -> bool {
    match expr.node() {
        Node::Func(Func::Max | Func::Min, _) => !random_symbols(expr).is_empty(),
        _ => expr.args().iter().any(contains_extremum),
    }
}

/// The conditions in groups that have no random variable in common, nor
/// variables of the same space.
fn independent_groups(conditions: &[Expr]) -> Vec<Vec<Expr>> {
    let mut groups: Vec<(Vec<Expr>, Vec<Expr>)> = vec![];
    for condition in conditions {
        let mut spaces: Vec<Expr> = random_symbols(condition)
            .iter()
            .map(|v| rv_pspace(v).clone())
            .collect();
        let mut members = vec![condition.clone()];
        let (shared, apart): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|(known, _)| known.iter().any(|s| spaces.contains(s)));
        for (known, others) in shared {
            spaces.extend(known);
            members.extend(others);
        }
        groups = apart;
        groups.push((spaces, members));
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

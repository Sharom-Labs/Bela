//! The queries of `sympy/stats/rv.py`: `given`, `density`, `cdf`,
//! `characteristic_function`, `moment_generating_function`, `where`,
//! `quantile`, and the independence tests.
#[allow(unused_imports)]
use crate::prelude::*;

use super::frv::FiniteDensity;
use super::pspace::PspaceContextInternal;
use super::{
    StatsClass, class_of, is_random, is_random_symbol, random_symbols, rv_pspace, rv_symbol,
};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};

use StatsClass as C;

/// The density of a random expression: an expression (a distribution or a
/// `Lambda`), or the dict of a finite one.
pub enum Density {
    Expr(Expr),
    Finite(FiniteDensity),
}

/// `density(a) != density(b)` as Python compares them.
fn density_eq(a: &Density, b: &Density) -> bool {
    match (a, b) {
        (Density::Expr(x), Density::Expr(y)) => x == y,
        (Density::Finite(x), Density::Finite(y)) => {
            x.len() == y.len() && x.iter().all(|p| y.contains(p))
        }
        _ => false,
    }
}

/// Independent Poisson counts add by multiplying their generating functions.
/// Use their combined rate instead of expanding a convolution of unbounded
/// Kronecker-delta sums before the density's argument is even supplied.
fn poisson_sum_density(cx: &crate::Context, expr: &Expr) -> Result<Option<Expr>> {
    let Node::Add(terms) = expr.node() else {
        return Ok(None);
    };
    let mut names = std::collections::HashSet::with_capacity(terms.len());
    let mut rates = Vec::with_capacity(terms.len());
    for rv in terms.iter() {
        if !is_random_symbol(rv) || !names.insert(rv_symbol(rv)) {
            return Ok(None);
        }
        let ps = rv_pspace(rv);
        if class_of(ps) != Some(C::SingleDiscretePSpace) {
            return Ok(None);
        }
        let dist = &ps.args()[1];
        if class_of(dist) != Some(C::PoissonDistribution) {
            return Ok(None);
        }
        let rate = &dist.args()[0];
        if is_random(rate) || crate::assume::facts(rate).positive() != Some(true) {
            return Ok(None);
        }
        rates.push(rate.clone());
    }
    let dist = cx.stats_new(C::PoissonDistribution, vec![cx.add(rates)?])?;
    let z = cx.real_dummy("z");
    let support = cx.set_singleton(Compound::Naturals0);
    let supported = cx.set_contains(&support, &z)?;
    let pmf = cx.dist_pdf(&dist, &z)?;
    let value = cx.piecewise_new(vec![(pmf, supported), (cx.zero(), cx.boolean(true))], true)?;
    cx.lambda1(&z, &value).map(Some)
}

#[allow(dead_code)]
fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QueryContext {
    /// `given(expr, condition)`: `expr` with its random symbols in the
    /// space conditioned on `condition`.
    fn stats_given(&self, expr: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    /// `pspace_independent(a, b)`: True when the spaces of `a` and `b`
    /// share no symbols, False when they share a random symbol.
    fn pspace_independent(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// `dependent(a, b)`.
    fn stats_dependent(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `density(expr, condition, evaluate)` (`Density(expr,
    /// condition).doit(evaluate)`).
    fn stats_density(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Density>;
    /// `cdf(expr, condition, evaluate)`.
    fn stats_cdf(&self, expr: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Density>;
    /// `characteristic_function(expr, condition, evaluate)` (`cf`) and
    /// `moment_generating_function(expr, condition, evaluate)`.
    fn stats_transform(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
        cf: bool,
    ) -> Result<Expr>;
    /// `where(condition, given_condition)`.
    fn stats_where(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr>;
    /// `quantile(expr, evaluate)`.
    fn stats_quantile(&self, expr: &Expr, evaluate: bool) -> Result<Expr>;
}

impl QueryContext for crate::Context {
    fn stats_given(&self, expr: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let Some(condition) = condition else {
            return Ok(expr.clone());
        };
        if !is_random(condition) || self.pspace_independent(expr, condition)? == Some(true) {
            return Ok(expr.clone());
        }
        let fixed = is_random_symbol(condition).then_some(condition);
        let condition = if fixed.is_some() {
            self.relational(Compound::Equality, condition, rv_symbol(condition))?
        } else {
            condition.clone()
        };
        let condsymbols = random_symbols(&condition);
        let is_eq = matches!(condition.node(), Node::Compound(Compound::Equality, _));
        if is_eq && condsymbols.len() == 1 {
            let dom = self.pspace_domain(&self.stats_pspace(expr)?)?;
            if !class_of(&dom).is_some_and(StatsClass::is_conditional_domain) {
                let rv = &condsymbols[0];
                let items = if let Some(fixed) = fixed {
                    // Conditioning on an observation by name fixes the random
                    // variable to that observation in its own support. It is
                    // not an equation at an arbitrary point of the complex plane.
                    vec![rv_symbol(fixed).clone()]
                } else {
                    let f = self.sub(&condition.args()[0], &condition.args()[1])?;
                    let complexes = self.set_singleton(Compound::Complexes);
                    let mut results = crate::ext::solve::solveset(self, &f, rv, &complexes)?;
                    if let Node::Compound(Compound::Intersection, a) = results.node() {
                        let reals = self.set_singleton(Compound::Reals);
                        if a.contains(&reals) {
                            results = a[1].clone();
                        }
                    }
                    self.set_elements(&results)?
                };
                let mut sums: Option<Expr> = None;
                for res in items {
                    let temp = self.subs(expr, rv, &res)?;
                    // SymPy compares with Python bools: `Integer(1) == True`
                    // and `Integer(0) == False` hold (int semantics).
                    if temp == self.boolean(true) || temp == self.one() {
                        return Ok(self.boolean(true));
                    }
                    if temp != self.boolean(false) && !temp.is_zero() {
                        sums = Some(match sums {
                            None => temp,
                            Some(s) => self.add([s, temp])?,
                        });
                    }
                }
                return Ok(match sums {
                    None => self.boolean(false),
                    Some(s) if s.is_zero() => self.boolean(false),
                    Some(s) => s,
                });
            }
        }
        let tup = self.tuple_(vec![expr.clone(), condition.clone()]);
        let fullspace = self.stats_pspace(&tup)?;
        let space = self.pspace_conditional_space(&fullspace, &condition)?;
        let full_values = self.pspace_values(&fullspace)?;
        let new_values = self.pspace_values(&space)?;
        let mut swap = vec![];
        for a in &full_values {
            let b = new_values
                .iter()
                .find(|b| rv_symbol(b) == rv_symbol(a))
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            swap.push((a.clone(), b.clone()));
        }
        self.xreplace_map(expr, &swap)
    }
    fn pspace_independent(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let a_symbols = self.pspace_symbols(&self.stats_pspace(b)?)?;
        let b_symbols = self.pspace_symbols(&self.stats_pspace(a)?)?;
        let ra = random_symbols(a);
        let rb = random_symbols(b);
        if ra.iter().any(|r| rb.contains(r)) {
            return Ok(Some(false));
        }
        if !a_symbols.iter().any(|s| b_symbols.contains(s)) {
            return Ok(Some(true));
        }
        Ok(None)
    }
    fn stats_dependent(&self, a: &Expr, b: &Expr) -> Result<bool> {
        if self.pspace_independent(a, b)? == Some(true) {
            return Ok(false);
        }
        let z = self.symbol_with_facts("z", &[(crate::assume::Fact::Real, true)])?;
        let eqb = self.relational(Compound::Equality, b, &z)?;
        let da_cond = self.stats_density(a, Some(&eqb), true)?;
        let da = self.stats_density(a, None, true)?;
        if !density_eq(&da_cond, &da) {
            return Ok(true);
        }
        let eqa = self.relational(Compound::Equality, a, &z)?;
        let db_cond = self.stats_density(b, Some(&eqa), true)?;
        let db = self.stats_density(b, None, true)?;
        Ok(!density_eq(&db_cond, &db))
    }
    fn stats_density(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Density> {
        if class_of(expr).is_some_and(StatsClass::is_single_finite) {
            return Ok(match self.finite_dist_dict(expr)? {
                super::frv::DistDict::Dict(d) => Density::Finite(d),
                super::frv::DistDict::Density(e) => Density::Expr(e),
            });
        }
        let expr = match condition {
            Some(c) => self.stats_given(expr, Some(c))?,
            None => expr.clone(),
        };
        if random_symbols(&expr).is_empty() {
            let x = self.symbol("x");
            let d = self.func(Func::DiracDelta, &[self.sub(&x, &expr)?])?;
            return self.lambda1(&x, &d).map(Density::Expr);
        }
        if is_random_symbol(&expr) {
            let ps = rv_pspace(&expr);
            match class_of(ps) {
                Some(c)
                    if c.is_single_pspace() || matches!(c, C::JointPSpace | C::MatrixPSpace) =>
                {
                    return Ok(Density::Expr(ps.args()[1].clone()));
                }
                Some(C::RandomMatrixPSpace) => {
                    return Ok(Density::Expr(ps.args()[1].clone()));
                }
                _ => {}
            }
        }
        if evaluate
            && condition.is_none()
            && let Some(d) = poisson_sum_density(self, &expr)?
        {
            return Ok(Density::Expr(d));
        }
        let ps = self.stats_pspace(&expr)?;
        let r = if class_of(&ps) == Some(C::CompoundPSpace) {
            self.compound_density(&ps, &expr, evaluate)?
        } else if !evaluate && class_of(&ps) == Some(C::IndependentProductPSpace) {
            Density::Expr(self.product_density(&ps, &expr, false)?)
        } else {
            self.pspace_compute_density(&ps, &expr)?
        };
        Ok(match r {
            Density::Expr(e) if evaluate => Density::Expr(self.doit(&e)?),
            r => r,
        })
    }
    fn stats_cdf(&self, expr: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Density> {
        if let Some(c) = condition {
            let g = self.stats_given(expr, Some(c))?;
            return self.stats_cdf(&g, None, true);
        }
        let ps = self.stats_pspace(expr)?;
        let r = self.pspace_compute_cdf(&ps, expr)?;
        Ok(match r {
            Density::Expr(e) if evaluate => Density::Expr(self.doit(&e)?),
            r => r,
        })
    }
    fn stats_transform(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
        cf: bool,
    ) -> Result<Expr> {
        if let Some(c) = condition {
            let g = self.stats_given(expr, Some(c))?;
            return self.stats_transform(&g, None, true, cf);
        }
        let ps = self.stats_pspace(expr)?;
        let r = self.pspace_compute_transform(&ps, expr, cf)?;
        if evaluate { self.doit(&r) } else { Ok(r) }
    }
    fn stats_where(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr> {
        if let Some(g) = given {
            let c = self.stats_given(condition, Some(g))?;
            return self.stats_where(&c, None);
        }
        let ps = self.stats_pspace(condition)?;
        self.pspace_where(&ps, condition)
    }
    fn stats_quantile(&self, expr: &Expr, evaluate: bool) -> Result<Expr> {
        let ps = self.stats_pspace(expr)?;
        let r = self.pspace_compute_quantile(&ps, expr)?;
        if evaluate { self.doit(&r) } else { Ok(r) }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QueryContextInternal {
    /// The density of `expr` as an expression (`density(expr)` where it is
    /// not a dict).
    fn query_density_expr(&self, expr: &Expr) -> Result<Expr>;
}

impl QueryContextInternal for crate::Context {
    fn query_density_expr(&self, expr: &Expr) -> Result<Expr> {
        match self.stats_density(expr, None, true)? {
            Density::Expr(e) => Ok(e),
            Density::Finite(_) => Err(Error::Type(
                "'FiniteDensity' object is not a distribution".into(),
            )),
        }
    }
}

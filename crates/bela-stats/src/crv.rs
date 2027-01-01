//! Continuous probability spaces (`ContinuousPSpace` and
//! `SingleContinuousPSpace` of `sympy/stats/crv.py`): expectations and
//! probabilities as integrals of the density.
#[allow(unused_imports)]
use crate::prelude::*;

use super::query::Density;
use super::{
    StatsClass, class_of, is_random, not_implemented, random_symbols, rv_symbol, value_error,
};
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use bela_sets::prelude::IntersectionContextInternal as _;

use StatsClass as C;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CrvContextInternal {
    /// `SingleContinuousPSpace.compute_expectation(expr, rvs, evaluate)`.
    fn single_cont_expectation(
        &self,
        ps: &Expr,
        expr: &Expr,
        rvs: Option<&[Expr]>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `ContinuousPSpace.compute_expectation(expr, rvs)`.
    fn cont_expectation(&self, ps: &Expr, expr: &Expr, rvs: Option<&[Expr]>) -> Result<Expr>;
    /// `SingleContinuousPSpace.compute_density(expr)`: the distribution
    /// itself, or the density of a function of the variable from the
    /// solutions of `expr = y`.
    fn single_cont_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `ContinuousPSpace.compute_density(expr)`.
    fn cont_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// The density of `expr` as a callable (`compute_density`'s value).
    fn density_callable(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `SingleContinuousPSpace.compute_cdf(expr)`.
    fn single_cont_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// The left end of the domain's set, which must be an Interval.
    fn interval_set(&self, ps: &Expr, msg: &str, not_impl: bool) -> Result<Expr>;
    /// `ContinuousPSpace.compute_cdf(expr)`.
    fn cont_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `ContinuousPSpace.compute_characteristic_function(expr)` (`cf`) and
    /// `compute_moment_generating_function(expr)`.
    fn cont_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr>;
    /// `ContinuousPSpace.compute_quantile(expr)`.
    fn cont_quantile(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `ContinuousPSpace.probability(condition)`.
    fn cont_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `ContinuousPSpace.where(condition)`.
    fn cont_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `ContinuousPSpace.conditional_space(condition)`.
    fn cont_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
}

impl CrvContextInternal for crate::Context {
    fn single_cont_expectation(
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
            Err(Error::Pole(_)) => {
                let f = self.mul([expr, self.pspace_pdf(ps)?])?;
                let lim = self.interval_limit(x, &self.pspace_set(ps)?)?;
                self.limits_new(Compound::Integral, &f, &[lim], 1)
            }
            r => r,
        }
    }
    fn cont_expectation(&self, ps: &Expr, expr: &Expr, rvs: Option<&[Expr]>) -> Result<Expr> {
        let all;
        let rvs = match rvs {
            Some(r) => r,
            None => {
                all = self.pspace_values(ps)?;
                &all
            }
        };
        let expr = self.rv_to_symbols(expr, rvs)?;
        let syms: Vec<Expr> = rvs.iter().map(|rv| rv_symbol(rv).clone()).collect();
        let f = self.mul([self.pspace_pdf(ps)?, expr])?;
        self.domain_compute_expectation(&self.pspace_domain(ps)?, &f, Some(&syms))
    }
    fn single_cont_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let value = self.pspace_value(ps)?;
        if *expr == value {
            return self.pspace_density(ps);
        }
        Ok(super::transformed::density(self, ps, expr)?.density)
    }
    fn cont_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let values = self.pspace_values(ps)?;
        if values.contains(expr) {
            let others: Vec<Expr> = values
                .iter()
                .filter(|v| *v != expr)
                .map(|v| rv_symbol(v).clone())
                .collect();
            let pdf = self.domain_compute_expectation(
                &self.pspace_domain(ps)?,
                &self.pspace_pdf(ps)?,
                Some(&others),
            )?;
            return self.lambda1(rv_symbol(expr), &pdf);
        }
        let z = self.real_dummy("z");
        if let Some(law) = super::transformed::normal_combination(self, expr)? {
            return self.lambda1(&z, &self.call_density(&law, std::slice::from_ref(&z))?);
        }
        if super::pspace::contains_extremum(expr) {
            return Err(super::pspace::extremum_refusal());
        }
        let d = self.func(Func::DiracDelta, &[self.sub(expr, &z)?])?;
        let e = self.cont_expectation(ps, &d, None)?;
        self.lambda1(&z, &e)
    }
    fn density_callable(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        match self.pspace_compute_density(ps, expr)? {
            Density::Expr(e) => Ok(e),
            Density::Finite(_) => Err(Error::Type("a finite density".into())),
        }
    }
    fn single_cont_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        if *expr == self.pspace_value(ps)? {
            let z = self.real_dummy("z");
            let c = self.dist_cdf(&ps.args()[1], &z)?;
            return self.lambda1(&z, &c);
        }
        self.cont_cdf(ps, expr)
    }
    fn interval_set(&self, ps: &Expr, msg: &str, not_impl: bool) -> Result<Expr> {
        let set = self.domain_set(&self.pspace_domain(ps)?)?;
        if !matches!(set.node(), Node::Compound(Compound::Interval, _)) {
            return Err(if not_impl {
                not_implemented(msg)
            } else {
                value_error(msg)
            });
        }
        Ok(set)
    }
    fn cont_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let set = self.interval_set(
            ps,
            "CDF not well defined on multivariate expressions",
            false,
        )?;
        let single = class_of(ps) == Some(C::SingleContinuousPSpace);
        let (d, left) = if single && *expr != self.pspace_value(ps)? {
            let found = super::transformed::distribution(self, ps, expr, true)?;
            if let Some(cdf) = found.cdf {
                return Ok(cdf);
            }
            (found.density, found.low)
        } else {
            (self.density_callable(ps, expr)?, set.args()[0].clone())
        };
        let x = self.real_dummy("x");
        let z = self.real_dummy("z");
        let dx = self.call_density(&d, std::slice::from_ref(&x))?;
        let limit = self.tuple_(vec![x, left.clone(), z.clone()]);
        let cdf = crate::integration::of_density(|| self.stats_integrate(&dx, &limit))?;
        let cond = self.relational(Compound::GreaterThan, &z, &left)?;
        let pw = self.piecewise_new(vec![(cdf, cond), (self.zero(), self.boolean(true))], true)?;
        self.lambda1(&z, &pw)
    }
    fn cont_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr> {
        let what = if cf {
            "Characteristic function of multivariate expressions not implemented"
        } else {
            "Moment generating function of multivariate expressions not implemented"
        };
        self.interval_set(ps, what, true)?;
        let d = self.density_callable(ps, expr)?;
        let x = self.real_dummy("x");
        let t = self.real_dummy("t");
        let tx = self.mul([t.clone(), x.clone()])?;
        let arg = if cf {
            self.mul([self.special(Special::ImaginaryUnit), tx])?
        } else {
            tx
        };
        let f = self.mul([
            self.func(Func::Exp, &[arg])?,
            self.call_density(&d, std::slice::from_ref(&x))?,
        ])?;
        let oo = self.special(Special::Infinity);
        let lim = self.tuple_(vec![x, self.neg(&oo)?, oo]);
        let r = self.stats_integrate(&f, &lim)?;
        self.lambda1(&t, &r)
    }
    fn cont_quantile(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        self.interval_set(
            ps,
            "Quantile not well defined on multivariate expressions",
            false,
        )?;
        let d = self.cont_cdf(ps, expr)?;
        let x = self.real_dummy("x");
        let p = self.stats_dummy("p", &[(crate::assume::Fact::Positive, true)]);
        let set = if *expr == self.pspace_value(ps)? {
            self.pspace_set(ps)?
        } else {
            self.set_singleton(Compound::Reals)
        };
        let eq = self.sub(&self.lambda_call1(&d, &x)?, &p)?;
        let q = crate::ext::solve::solveset(self, &eq, &x, &set)?;
        self.lambda1(&p, &q)
    }
    fn cont_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let z = self.real_dummy("z");
        let mut cond_inv = false;
        let condition = match condition.node() {
            Node::Compound(Compound::Unequality, a) => {
                cond_inv = true;
                self.relational(Compound::Equality, &a[0], &a[1])?
            }
            _ => condition.clone(),
        };
        match self.cont_where(ps, &condition) {
            Ok(domain) => {
                let dsym = &domain.args()[0];
                let rv = self
                    .pspace_values(ps)?
                    .into_iter()
                    .find(|rv| rv_symbol(rv) == dsym)
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                let pdf = self.density_callable(ps, &rv)?;
                let set = self.domain_set(&domain)?;
                if matches!(
                    set.node(),
                    Node::Compound(Compound::EmptySet | Compound::FiniteSet, _)
                ) {
                    return Ok(super::pspace::zero_or_one(self, cond_inv));
                }
                let pz = self.call_density(&pdf, std::slice::from_ref(&z))?;
                if let Node::Compound(Compound::Union, parts) = set.node() {
                    let mut total = self.zero();
                    for sub in parts.iter() {
                        if matches!(sub.node(), Node::Compound(Compound::Interval, _)) {
                            let lim = self.interval_limit(&z, sub)?;
                            let i = self.limits_new(Compound::Integral, &pz, &[lim], 1)?;
                            total = self.add([total, i])?;
                        }
                    }
                    return Ok(total);
                }
                let lim = match self.interval_limit(&z, &set) {
                    Err(error @ Error::NotImplemented(_))
                        if class_of(ps) == Some(C::SingleContinuousPSpace) =>
                    {
                        if let Some(value) =
                            closed_threshold_probability(self, ps, &rv, &condition)?
                        {
                            return Ok(value);
                        }
                        return Err(error);
                    }
                    other => other?,
                };
                self.limits_new(Compound::Integral, &pz, &[lim], 1)
            }
            Err(Error::NotImplemented(_)) => {
                let Node::Compound(k, a) = condition.node() else {
                    return Err(Error::Attribute(
                        "'BooleanAtom' object has no attribute 'lhs'".into(),
                    ));
                };
                let k = *k;
                if !k.is_relational() {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'lhs'",
                        k.name()
                    )));
                }
                let expr = self.sub(&a[0], &a[1])?;
                let (dens, comp) = if !is_random(&expr) {
                    (self.pspace_density(ps)?, a[1].clone())
                } else {
                    (self.query_density_expr(&expr)?, self.zero())
                };
                let dens = if class_of(&dens).is_some_and(StatsClass::is_continuous_distribution) {
                    dens
                } else {
                    // The density is zero for the values it doesn't take.
                    let oo = self.special(Special::Infinity);
                    let set = self.interval(&self.neg(&oo)?, &oo, false, false)?;
                    self.stats_new(C::ContinuousDistributionHandmade, vec![dens, set])?
                };
                let space = self.stats_new(C::SingleContinuousPSpace, vec![z, dens])?;
                let v = self.pspace_value(&space)?;
                let c = self.relational(k, &v, &comp)?;
                // `space.probability(...)` recurses without end when the new
                // space's `where` fails again (a random symbol outside the
                // space): SymPy's RecursionError, not a native stack overflow.
                let result = crate::recursion::nested(|| self.pspace_probability(&space, &c))??;
                if cond_inv {
                    return self.sub(&self.one(), &result);
                }
                Ok(result)
            }
            Err(e) => Err(e),
        }
    }
    fn cont_where(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let mut rvs = random_symbols(condition);
        rvs.dedup();
        let values = self.pspace_values(ps)?;
        if !(rvs.len() == 1 && values.contains(&rvs[0])) {
            return Err(not_implemented(
                "Multiple continuous random variables not supported",
            ));
        }
        let rv = &rvs[0];
        let interval = self.reduce_rational_inequalities_wrap(condition, rv)?;
        let set = self.domain_set(&self.pspace_domain(ps)?)?;
        let interval = self.intersect_with_endpoint_assumptions(vec![interval, set])?;
        self.stats_new(
            C::SingleContinuousDomain,
            vec![rv_symbol(rv).clone(), interval],
        )
    }
    fn cont_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let values = self.pspace_values(ps)?;
        let condition = self.rv_to_symbols(condition, &values)?;
        let domain = self.stats_new(
            C::ConditionalContinuousDomain,
            vec![self.pspace_domain(ps)?, condition],
        )?;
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
        self.stats_new(C::ContinuousPSpace, vec![domain, density])
    }
}

/// A symbolic support intersection may not be a single Interval until its
/// endpoint is ordered against the support. For an ordinary CDF, the mass
/// on either side of a real threshold is available without that ordering.
fn closed_threshold_probability(
    c: &crate::Context,
    ps: &Expr,
    rv: &Expr,
    condition: &Expr,
) -> Result<Option<Expr>> {
    use super::dist::{DistContextInternal as _, Form};
    let Node::Compound(op, args) = condition.node() else {
        return Ok(None);
    };
    let lhs_upper = match op {
        Compound::StrictGreaterThan | Compound::GreaterThan => true,
        Compound::StrictLessThan | Compound::LessThan => false,
        _ => return Ok(None),
    };
    let (threshold, reversed) = if &args[0] == rv {
        (&args[1], false)
    } else if &args[1] == rv {
        (&args[0], true)
    } else {
        return Ok(None);
    };
    let upper_tail = lhs_upper != reversed;
    if facts(threshold).extended_real() != Some(true) || is_random(threshold) {
        return Ok(None);
    }
    let distribution = &ps.args()[1];
    let support = c.dist_set(distribution)?;
    let Node::Compound(Compound::Interval, ends) = support.node() else {
        return Ok(None);
    };
    let Some(cdf) = c.dist_closed_form(distribution, Form::Cdf, threshold)? else {
        return Ok(None);
    };
    let below = c.relational(Compound::LessThan, threshold, &ends[0])?;
    let above = c.relational(Compound::GreaterThan, threshold, &ends[1])?;
    let truth = c.boolean(true);
    // Clamp even when the distribution's CDF formula is only an interior
    // formula. Endpoint mass is zero for a continuous law.
    let result = if upper_tail {
        vec![
            (c.one(), below),
            (c.zero(), above),
            (c.sub(&c.one(), &cdf)?, truth),
        ]
    } else {
        vec![(c.zero(), below), (c.one(), above), (cdf, truth)]
    };
    c.piecewise_new(result, true).map(Some)
}

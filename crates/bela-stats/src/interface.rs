//! The functions of `sympy/stats/rv_interface.py` and the entry points
//! `P` and `E` of `rv.py`: probabilities, expectations, moments, variance,
//! covariance, entropy and medians.
#[allow(unused_imports)]
use crate::prelude::*;

use super::query::Density;
use super::symbolic::StatsHints;
use super::{StatsClass, class_of, is_random, not_implemented};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Special};

use StatsClass as C;

/// Python's `bool()` of a relational.
fn truth(c: &Context, e: &Expr) -> Result<bool> {
    if *e == c.boolean(true) {
        Ok(true)
    } else if *e == c.boolean(false) {
        Ok(false)
    } else {
        Err(Error::Type(
            "cannot determine truth value of Relational".into(),
        ))
    }
}

#[allow(dead_code)]
fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), crate::expr::Node::Special(Special::NaN))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InterfaceContext {
    /// `P(condition, given_condition, evaluate)`.
    fn stats_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `E(expr, condition, evaluate)`.
    fn stats_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `moment(X, n, c, condition, evaluate)`.
    fn stats_moment(
        &self,
        x: &Expr,
        n: &Expr,
        c: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `cmoment(X, n, condition, evaluate)`.
    fn stats_cmoment(
        &self,
        x: &Expr,
        n: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `variance(X, condition, evaluate)`.
    fn stats_variance(&self, x: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Expr>;
    /// `std(X, condition)`.
    fn stats_std(&self, x: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Expr>;
    /// `covariance(X, Y, condition, evaluate)`.
    fn stats_covariance(
        &self,
        x: &Expr,
        y: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `correlation(X, Y, condition)`.
    fn stats_correlation(&self, x: &Expr, y: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    /// `smoment(X, n, condition)`.
    fn stats_smoment(&self, x: &Expr, n: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    /// `factorial_moment(X, n, condition)`.
    fn stats_factorial_moment(&self, x: &Expr, n: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    /// `coskewness(X, Y, Z, condition)`.
    fn stats_coskewness(
        &self,
        x: &Expr,
        y: &Expr,
        z: &Expr,
        condition: Option<&Expr>,
    ) -> Result<Expr>;
    /// `entropy(expr, condition, b=base)`.
    fn stats_entropy(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        base: Option<&Expr>,
    ) -> Result<Expr>;
    /// `median(X)`.
    fn stats_median(&self, x: &Expr) -> Result<Expr>;
}

impl InterfaceContext for crate::Context {
    fn stats_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let p = self.probability_node(condition, given)?;
        if evaluate {
            return self.probability_doit(&p, StatsHints::default());
        }
        Ok(p)
    }
    fn stats_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        if !is_random(expr) {
            return Ok(expr.clone());
        }
        let e = self.expectation_node(expr, condition)?;
        if evaluate && class_of(&e) == Some(C::Expectation) {
            return self.expectation_doit(&e, StatsHints::default());
        }
        Ok(e)
    }
    fn stats_moment(
        &self,
        x: &Expr,
        n: &Expr,
        c: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let mut args = vec![x.clone(), n.clone(), c.clone()];
        args.extend(condition.cloned());
        let m = self.stats_new(C::Moment, args)?;
        if evaluate {
            return self.stats_node_doit(C::Moment, &m, m.args().to_vec());
        }
        self.rewrite_all(&m, "Integral")
    }
    fn stats_cmoment(
        &self,
        x: &Expr,
        n: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let mut args = vec![x.clone(), n.clone()];
        args.extend(condition.cloned());
        let m = self.stats_new(C::CentralMoment, args)?;
        if evaluate {
            return self.stats_node_doit(C::CentralMoment, &m, m.args().to_vec());
        }
        self.rewrite_all(&m, "Integral")
    }
    fn stats_variance(&self, x: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Expr> {
        if self.has_no_space(x)? {
            return self.variance_node(x, condition);
        }
        self.stats_cmoment(x, &self.int(2), condition, evaluate)
    }
    fn stats_std(&self, x: &Expr, condition: Option<&Expr>, evaluate: bool) -> Result<Expr> {
        self.sqrt(&self.stats_variance(x, condition, evaluate)?)
    }
    fn stats_covariance(
        &self,
        x: &Expr,
        y: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        if self.has_no_space(x)? || self.has_no_space(y)? {
            return self.covariance_node(x, y, condition);
        }
        let ex = self.stats_expectation(x, condition, evaluate)?;
        let ey = self.stats_expectation(y, condition, evaluate)?;
        let prod = self.mul([self.sub(x, &ex)?, self.sub(y, &ey)?])?;
        self.stats_expectation(&prod, condition, evaluate)
    }
    fn stats_correlation(&self, x: &Expr, y: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let cov = self.stats_covariance(x, y, condition, true)?;
        let sx = self.stats_std(x, condition, true)?;
        let sy = self.stats_std(y, condition, true)?;
        self.div(&cov, &self.mul([sx, sy])?)
    }
    fn stats_smoment(&self, x: &Expr, n: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let sigma = self.stats_std(x, condition, true)?;
        let f = self.pow(&self.div(&self.one(), &sigma)?, n)?;
        let cm = self.stats_cmoment(x, n, condition, true)?;
        self.mul([f, cm])
    }
    fn stats_factorial_moment(&self, x: &Expr, n: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let ff = self.func(Func::FallingFactorial, &[x.clone(), n.clone()])?;
        self.stats_expectation(&ff, condition, true)
    }
    fn stats_coskewness(
        &self,
        x: &Expr,
        y: &Expr,
        z: &Expr,
        condition: Option<&Expr>,
    ) -> Result<Expr> {
        let d = |v: &Expr| -> Result<Expr> {
            self.sub(v, &self.stats_expectation(v, condition, true)?)
        };
        let num = self.stats_expectation(&self.mul([d(x)?, d(y)?, d(z)?])?, condition, true)?;
        let den = self.mul([
            self.stats_std(x, condition, true)?,
            self.stats_std(y, condition, true)?,
            self.stats_std(z, condition, true)?,
        ])?;
        self.div(&num, &den)
    }
    fn stats_entropy(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        base: Option<&Expr>,
    ) -> Result<Expr> {
        let e = self.func(Func::Exp, &[self.one()])?;
        let base = base.cloned().unwrap_or(e);
        let mut density = self.stats_density(expr, condition, true)?;
        if let Density::Expr(law) = &density
            && !base.is_one()
            && class_of(law).is_some_and(StatsClass::is_single_finite)
            && let super::frv::DistDict::Dict(d) = self.finite_dist_dict(law)?
        {
            // By the outcomes, so that those of probability 0 can be left out.
            density = Density::Finite(d);
        }
        match density {
            // A finite density with `b` given comes from a single random
            // symbol: SymPy's `density` returns its distribution, not a
            // dict, and `entropy` takes `expectation(-log(pmf(X), 1))`, the
            // expectation of `zoo`. (SymPy's other finite densities pass
            // `b` on to `compute_density` and raise TypeError: not copied.)
            Density::Finite(_) if base.is_one() => Ok(self.zoo()),
            Density::Finite(d) => {
                let mut total = self.zero();
                for (_, p) in d {
                    // p*log(p) goes to 0 with p.
                    if p.is_zero() {
                        continue;
                    }
                    let t = self.neg(&self.mul([p.clone(), self.stats_log_base(&p, &base)?])?)?;
                    total = self.add([total, t])?;
                }
                Ok(total)
            }
            Density::Expr(pdf) => {
                let v = self.call_density(&pdf, std::slice::from_ref(expr))?;
                let l = self.neg(&self.stats_log_base(&v, &base)?)?;
                self.stats_expectation(&l, None, true)
            }
        }
    }
    fn stats_median(&self, x: &Expr) -> Result<Expr> {
        if !is_random(x) {
            return Ok(x.clone());
        }
        let ps = self.stats_pspace(x)?;
        let c = class_of(&ps).expect("a pspace");
        if c.is_finite_pspace() {
            let cdf = match self.pspace_compute_cdf(&ps, x)? {
                Density::Finite(d) => d,
                Density::Expr(_) => vec![],
            };
            let half = self.rational(1, 2)?;
            let mut result = vec![];
            for (key, value) in cdf {
                let ge = self.relational(Compound::GreaterThan, &value, &half)?;
                if !truth(self, &ge)? {
                    continue;
                }
                let eq = self.relational(Compound::Equality, x, &key)?;
                let p = self.pspace_probability(&ps, &eq)?;
                let lhs = self.add([self.sub(&self.one(), &value)?, p])?;
                let ge2 = self.relational(Compound::GreaterThan, &lhs, &half)?;
                if truth(self, &ge2)? {
                    result.push(key);
                }
            }
            return self.finite_set(result, true);
        }
        if c.is_continuous_pspace() || c.is_discrete_pspace() {
            let cdf = match self.pspace_compute_cdf(&ps, x)? {
                Density::Expr(e) => e,
                Density::Finite(_) => return Err(not_implemented("median")),
            };
            let xd = self.stats_dummy("x", &[]);
            let f = self.sub(&self.lambda_call1(&cdf, &xd)?, &self.rational(1, 2)?)?;
            let f = self.piecewise_fold(&f, Some(true))?;
            return crate::ext::solve::solveset(self, &f, &xd, &self.pspace_set(&ps)?);
        }
        Err(not_implemented(format!(
            "The median of {} is not implemented.",
            crate::display::to_str(&ps)
        )))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InterfaceContextInternal {
    /// Whether `x` is random with the empty space `PSpace()`.
    fn has_no_space(&self, x: &Expr) -> Result<bool>;
    /// `log(x, base)`.
    fn stats_log_base(&self, x: &Expr, base: &Expr) -> Result<Expr>;
}

impl InterfaceContextInternal for crate::Context {
    fn has_no_space(&self, x: &Expr) -> Result<bool> {
        Ok(is_random(x) && self.stats_pspace(x)? == self.empty_pspace())
    }
    fn stats_log_base(&self, x: &Expr, base: &Expr) -> Result<Expr> {
        if base.is_one() {
            // `log(x, 1)` is `zoo` (`nan` for x = 1).
            return Ok(self.eval_log_base(x, base));
        }
        let num = self.func(Func::Log, std::slice::from_ref(x))?;
        let den = self.func(Func::Log, std::slice::from_ref(base))?;
        self.div(&num, &den)
    }
}

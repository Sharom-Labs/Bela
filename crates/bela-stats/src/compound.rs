//! Compound distributions (`sympy/stats/compound_rv.py`): distributions
//! with random parameters, and the space of a random variable with one,
//! which computes in the single space of the marginal distribution.
#[allow(unused_imports)]
use crate::prelude::*;

use super::query::Density;
use super::{
    StatsClass, class_of, is_random, not_implemented, random_symbols, rv_pspace, value_error,
};
use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Compound, Expr};

use StatsClass as C;

fn is_continuous(c: StatsClass) -> bool {
    c.is_continuous_distribution()
}

fn is_discrete(c: StatsClass) -> bool {
    c.is_discrete_distribution()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CompoundContext {
    /// `CompoundDistribution.pdf(x, evaluate)`: the parent's density with
    /// its random parameters marginalised out.
    fn compound_pdf(&self, cd: &Expr, x: &Expr, evaluate: bool) -> Result<Expr>;
    /// `CompoundDistribution.is_Continuous`, `is_Discrete` and `is_Finite`.
    fn compound_kind(&self, cd: &Expr) -> (bool, bool, bool);
}

impl CompoundContext for crate::Context {
    fn compound_pdf(&self, cd: &Expr, x: &Expr, evaluate: bool) -> Result<Expr> {
        let dist = &cd.args()[0];
        let randoms: Vec<Expr> = dist
            .args()
            .iter()
            .filter(|a| is_random(a))
            .cloned()
            .collect();
        let finite = self.parent_class(cd).is_single_finite();
        let y = if finite {
            self.stats_dummy("y", &[(Fact::Integer, true), (Fact::Negative, false)])
        } else {
            self.stats_dummy("y", &[])
        };
        let mut expr = self.dist_pdf(dist, &y)?;
        for rv in &randoms {
            expr = self.marginalise(&expr, rv, evaluate)?;
        }
        let l = self.lambda1(&y, &expr)?;
        self.lambda_call1(&l, x)
    }
    fn compound_kind(&self, cd: &Expr) -> (bool, bool, bool) {
        let pc = self.parent_class(cd);
        (is_continuous(pc), is_discrete(pc), pc.is_single_finite())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CompoundContextInternal {
    /// `CompoundDistribution(dist)`: `dist` itself when no parameter is
    /// random.
    fn compound_distribution_new(&self, dist: &Expr) -> Result<Expr>;
    /// `CompoundPSpace(s, distribution)`: a single space when the
    /// distribution isn't compound.
    fn compound_pspace_new(&self, s: &Expr, dist: &Expr) -> Result<Expr>;
    /// The class of the parent distribution of a compound distribution.
    fn parent_class(&self, cd: &Expr) -> StatsClass;
    /// `CompoundDistribution._marginalise(expr, rv, evaluate)`.
    fn marginalise(&self, expr: &Expr, rv: &Expr, evaluate: bool) -> Result<Expr>;
    /// `CompoundPSpace._get_newpspace(evaluate)`: the single space of the
    /// marginal distribution.
    fn compound_new_pspace(&self, ps: &Expr, evaluate: bool) -> Result<Expr>;
    /// `expr.subs({self.value: new_pspace.value})`.
    fn to_new_space(&self, ps: &Expr, new: &Expr, e: &Expr) -> Result<Expr>;
    /// `CompoundPSpace.compute_density(expr, compound_evaluate)`.
    fn compound_density(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Density>;
    /// `CompoundPSpace.compute_cdf(expr)`.
    fn compound_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Density>;
    /// `CompoundPSpace.compute_expectation(expr, rvs, evaluate)`.
    fn compound_expectation(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Expr>;
    /// `CompoundPSpace.probability(condition)`.
    fn compound_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
    /// `CompoundPSpace.conditional_space(condition)`.
    fn compound_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr>;
}

impl CompoundContextInternal for crate::Context {
    fn compound_distribution_new(&self, dist: &Expr) -> Result<Expr> {
        let c = class_of(dist);
        if !c.is_some_and(|c| is_continuous(c) || is_discrete(c) || c.is_single_finite()) {
            return Err(not_implemented(format!(
                "Compound Distribution for {} is not implemented yet",
                crate::display::to_str(dist)
            )));
        }
        if !dist.args().iter().any(|a| !random_symbols(a).is_empty()) {
            return Ok(dist.clone());
        }
        Ok(self.stats_raw(C::CompoundDistribution, vec![dist.clone()]))
    }
    fn compound_pspace_new(&self, s: &Expr, dist: &Expr) -> Result<Expr> {
        match class_of(dist) {
            Some(c) if is_continuous(c) => {
                self.stats_new(C::SingleContinuousPSpace, vec![s.clone(), dist.clone()])
            }
            Some(c) if is_discrete(c) => {
                self.stats_new(C::SingleDiscretePSpace, vec![s.clone(), dist.clone()])
            }
            Some(c) if c.is_single_finite() => {
                self.stats_new(C::SingleFinitePSpace, vec![s.clone(), dist.clone()])
            }
            Some(C::CompoundDistribution) => {
                Ok(self.stats_raw(C::CompoundPSpace, vec![s.clone(), dist.clone()]))
            }
            _ => Err(value_error(format!(
                "{} should be an isinstance of CompoundDistribution",
                crate::display::to_str(dist)
            ))),
        }
    }
    fn parent_class(&self, cd: &Expr) -> StatsClass {
        class_of(&cd.args()[0]).expect("a distribution")
    }
    fn marginalise(&self, expr: &Expr, rv: &Expr, evaluate: bool) -> Result<Expr> {
        let ps = rv_pspace(rv);
        let dist = self.pspace_distribution(ps)?;
        let dens = self.dist_pdf(&dist, rv)?;
        let dom = self.domain_set(&self.pspace_domain(ps)?)?;
        let f = self.mul([expr.clone(), dens])?;
        let lim = self.tuple_(vec![rv.clone(), self.set_inf(&dom)?, self.set_sup(&dom)?]);
        let k = if self.pspace_is_discrete(ps) == Some(true)
            || self.pspace_is_finite(ps) == Some(true)
        {
            Compound::Sum
        } else {
            Compound::Integral
        };
        let e = self.limits_new(k, &f, &[lim], 1)?;
        if !evaluate {
            return Ok(e);
        }
        if k == Compound::Sum {
            // The core sums over symbols: the random symbol as a dummy with
            // its facts (the sum is free of it).
            use crate::assume::{Fact, ask};
            let given: Vec<(Fact, bool)> =
                [Fact::Real, Fact::Integer, Fact::Positive, Fact::Finite]
                    .into_iter()
                    .filter_map(|f| ask(rv, f).map(|v| (f, v)))
                    .collect();
            let d = self.dummy(Some("y"), &given, None)?;
            let e = self.xreplace_map(&e, &[(rv.clone(), d.clone())])?;
            // A sum left unevaluated keeps the random symbol, as SymPy's.
            let r = self.doit(&e)?;
            return self.xreplace_map(&r, &[(d, rv.clone())]);
        }
        self.doit(&e)
    }
    fn compound_new_pspace(&self, ps: &Expr, evaluate: bool) -> Result<Expr> {
        let sym = &ps.args()[0];
        let cd = &ps.args()[1];
        let parent = &cd.args()[0];
        let x = self.stats_dummy("x", &[]);
        let func = self.lambda1(&x, &self.compound_pdf(cd, &x, evaluate)?)?;
        let pdf = self.lambda1(sym, &self.lambda_call1(&func, sym)?)?;
        let set = self.dist_set(parent)?;
        let pc = self.parent_class(cd);
        if is_continuous(pc) {
            let d = self.stats_new(C::ContinuousDistributionHandmade, vec![pdf, set])?;
            return self.stats_new(C::SingleContinuousPSpace, vec![sym.clone(), d]);
        }
        if is_discrete(pc) {
            let d = self.stats_new(C::DiscreteDistributionHandmade, vec![pdf, set])?;
            return self.stats_new(C::SingleDiscretePSpace, vec![sym.clone(), d]);
        }
        let mut items = vec![];
        for k in self.set_elements(&set)? {
            let v = self.lambda_call1(&pdf, &k)?;
            items.push((k, v));
        }
        let dict = crate::build::dict_support::build_dict(self, items)?;
        let d = self.stats_new(C::FiniteDistributionHandmade, vec![dict])?;
        self.stats_new(C::SingleFinitePSpace, vec![sym.clone(), d])
    }
    fn to_new_space(&self, ps: &Expr, new: &Expr, e: &Expr) -> Result<Expr> {
        let old = self.pspace_value(ps)?;
        let nv = self.pspace_value(new)?;
        self.subs(e, &old, &nv)
    }
    fn compound_density(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Density> {
        let new = self.compound_new_pspace(ps, evaluate)?;
        let e = self.to_new_space(ps, &new, expr)?;
        self.pspace_compute_density(&new, &e)
    }
    fn compound_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Density> {
        let new = self.compound_new_pspace(ps, true)?;
        let e = self.to_new_space(ps, &new, expr)?;
        self.pspace_compute_cdf(&new, &e)
    }
    fn compound_expectation(&self, ps: &Expr, expr: &Expr, evaluate: bool) -> Result<Expr> {
        let new = self.compound_new_pspace(ps, evaluate)?;
        let e = self.to_new_space(ps, &new, expr)?;
        self.pspace_compute_expectation(&new, &e, None, evaluate)
    }
    fn compound_probability(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let new = self.compound_new_pspace(ps, true)?;
        let c = self.to_new_space(ps, &new, condition)?;
        self.pspace_probability(&new, &c)
    }
    fn compound_conditional_space(&self, ps: &Expr, condition: &Expr) -> Result<Expr> {
        let new = self.compound_new_pspace(ps, true)?;
        let c = self.to_new_space(ps, &new, condition)?;
        self.pspace_conditional_space(&new, &c)
    }
}

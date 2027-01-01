//! Finite random variables (`sympy/stats/frv.py` and the distributions of
//! `frv_types.py`): the sets, mass functions and dicts of the finite
//! distributions, and the finite probability spaces, which compute by
//! enumerating their domains.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::crv_types::spec;
use super::dist::Form;
use super::domain::FiniteElem;
use super::{
    StatsClass, class_of, is_random, not_implemented, random_symbols, rv_symbol, value_error,
};
use crate::assume::{Fact, ask, is_number};
use crate::build::dict_support::{build_dict, dict_items};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

use StatsClass as C;

/// A `FiniteDensity` (SymPy's `dict` subclass): values and their
/// probabilities, in insertion order.
pub type FiniteDensity = Vec<(Expr, Expr)>;

/// `dist.dict` of a finite distribution: a dict, or `Density(dist)` when
/// the distribution is symbolic.
pub enum DistDict {
    Dict(FiniteDensity),
    Density(Expr),
}

fn class(d: &Expr) -> Result<StatsClass> {
    class_of(d).ok_or_else(|| {
        Error::Type(format!(
            "{d} is not a finite distribution, domain, or space"
        ))
    })
}

fn d_insert(d: &mut FiniteDensity, k: Expr, v: Expr, c: &Context) -> Result<()> {
    if let Some(e) = d.iter_mut().find(|(k2, _)| *k2 == k) {
        e.1 = c.add([e.1.clone(), v])?;
    } else {
        d.push((k, v));
    }
    Ok(())
}

/// A finite probability space as `FinitePSpace` computes with it: the
/// domain and the density (keyed by elements, or by the values of a
/// single symbol when `by_value`).
pub(crate) struct FiniteSpace {
    pub domain: Expr,
    pub density: FiniteDensity,
    pub by_value: bool,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FrvContext {
    /// `dist.is_symbolic` of a finite distribution.
    fn finite_is_symbolic(&self, d: &Expr) -> bool;
    /// `dist.low` and `dist.high`.
    fn finite_low_high(&self, d: &Expr) -> Result<(Expr, Expr)>;
    /// `dist.dict`.
    fn finite_dist_dict(&self, d: &Expr) -> Result<DistDict>;
    /// `pspace._density` of a finite space, keyed by elements.
    fn finite_space_density(&self, ps: &Expr) -> Result<FiniteDensity>;
    /// Explicit base-class `FinitePSpace.compute_density`, without redispatch
    /// to a single-space specialization. The shared operation owns callbacks;
    /// this is its canonical immutable-space computational fast path.
    fn finite_pspace_compute_density(&self, ps: &Expr, expr: &Expr) -> Result<FiniteDensity>;
}

impl FrvContext for crate::Context {
    fn finite_is_symbolic(&self, d: &Expr) -> bool {
        let a = d.args();
        match class_of(d) {
            Some(C::DieDistribution | C::BinomialDistribution | C::BetaBinomialDistribution) => {
                !is_number(&a[0])
            }
            Some(C::HypergeometricDistribution | C::RobustSolitonDistribution) => {
                !a.iter().all(is_number)
            }
            _ => false,
        }
    }
    fn finite_low_high(&self, d: &Expr) -> Result<(Expr, Expr)> {
        let a = d.args();
        Ok(match class(d)? {
            C::DieDistribution => (self.one(), a[0].clone()),
            C::BinomialDistribution | C::BetaBinomialDistribution => (self.zero(), a[0].clone()),
            C::IdealSolitonDistribution | C::RobustSolitonDistribution => {
                (self.one(), a[0].clone())
            }
            C::HypergeometricDistribution => {
                let (big_n, m, n) = (&a[0], &a[1], &a[2]);
                let ne_false = |e: Expr| self.boolean(e != self.boolean(false));
                let high = self.piecewise_new(
                    vec![
                        (
                            n.clone(),
                            ne_false(self.relational(Compound::StrictLessThan, n, m)?),
                        ),
                        (m.clone(), self.boolean(true)),
                    ],
                    true,
                )?;
                let nm = self.sub(&self.add([n.clone(), m.clone()])?, big_n)?;
                let low = self.piecewise_new(
                    vec![
                        (
                            self.zero(),
                            ne_false(self.relational(
                                Compound::StrictGreaterThan,
                                &self.zero(),
                                &nm,
                            )?),
                        ),
                        (nm, self.boolean(true)),
                    ],
                    true,
                )?;
                (low, high)
            }
            c => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'low'",
                    c.name()
                )));
            }
        })
    }
    fn finite_dist_dict(&self, d: &Expr) -> Result<DistDict> {
        let a = d.args();
        let c = class(d)?;
        if c == C::FiniteDistributionHandmade {
            return Ok(DistDict::Dict(dict_items(&a[0]).unwrap_or_default()));
        }
        if self.finite_is_symbolic(d) {
            return Ok(DistDict::Density(
                self.stats_new(C::Density, vec![d.clone()])?,
            ));
        }
        match c {
            C::DiscreteUniformDistribution => {
                let p = self.rational(1, a.len() as i64)?;
                let set = self.finite_dist_set(d)?;
                Ok(DistDict::Dict(
                    set.args().iter().map(|k| (k.clone(), p.clone())).collect(),
                ))
            }
            C::BinomialDistribution => {
                let n = self.int_arg(&a[0])?;
                let mut out: FiniteDensity = vec![];
                for k in 0..=n {
                    let key = self.add([
                        self.mul([self.int(k), a[2].clone()])?,
                        self.mul([self.int(n - k), a[3].clone()])?,
                    ])?;
                    let v = self.finite_dist_pmf(d, &self.int(k))?;
                    // A later key replaces the value (a dict display).
                    match out.iter_mut().find(|(k2, _)| *k2 == key) {
                        Some(e) => e.1 = v,
                        None => out.push((key, v)),
                    }
                }
                Ok(DistDict::Dict(out))
            }
            C::IdealSolitonDistribution => {
                if matches!(a[0].node(), Node::Symbol(_)) {
                    return Ok(DistDict::Density(
                        self.stats_new(C::Density, vec![d.clone()])?,
                    ));
                }
                let k = self.int_arg(&a[0])?;
                let mut out = vec![(self.one(), self.rational(1, k)?)];
                for i in 2..=k {
                    out.push((self.int(i), self.rational(1, i * (i - 1))?));
                }
                Ok(DistDict::Dict(out))
            }
            _ => {
                let set = self.finite_dist_set(d)?;
                let mut out = vec![];
                for k in self.set_elements(&set)? {
                    let v = self.finite_dist_pmf(d, &k)?;
                    out.push((k, v));
                }
                Ok(DistDict::Dict(out))
            }
        }
    }
    fn finite_space_density(&self, ps: &Expr) -> Result<FiniteDensity> {
        match class(ps)? {
            C::SingleFinitePSpace => self.single_finite_density(ps),
            C::ProductFinitePSpace => self.product_finite_density(ps),
            _ => Ok(dict_items(&ps.args()[1]).unwrap_or_default()),
        }
    }
    fn finite_pspace_compute_density(&self, ps: &Expr, expr: &Expr) -> Result<FiniteDensity> {
        self.finite_compute_density(ps, &self.finite_space(ps)?, expr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FrvContextInternal {
    fn int_range(&self, lo: i64, hi: i64) -> Vec<Expr>;
    fn int_arg(&self, e: &Expr) -> Result<i64>;
    /// `dist.set` of a finite distribution (SymPy's Python sets as
    /// FiniteSets).
    fn finite_dist_set(&self, d: &Expr) -> Result<Expr>;
    /// The argument check of the `pmf`s.
    fn pmf_arg_check(&self, x: &Expr) -> Result<()>;
    /// `dist.pmf(x)` of a finite distribution.
    fn finite_dist_pmf(&self, d: &Expr, x: &Expr) -> Result<Expr>;
    /// `RobustSolitonDistribution.pmf(x)`.
    fn robust_soliton_pmf(&self, d: &Expr, x: &Expr) -> Result<Expr>;
    /// `R = c * log(k/delta) * k**0.5`.
    fn robust_soliton_r(&self, d: &Expr) -> Result<Expr>;
    /// `round(e)` of a number: Python's `round` of a SymPy number.
    fn round_half_even_expr(&self, e: &Expr) -> Result<Expr>;
    /// `Z = 1 + (sum(1/i for i in Range(1, round(k/R))) + log(R/delta))*R/k`.
    fn robust_soliton_z(&self, d: &Expr) -> Result<Expr>;
    /// `check(*args)` of `FiniteDistributionHandmade` and
    /// `DiscreteUniformDistribution`.
    fn finite_dist_check(&self, d: &Expr) -> Result<()>;
    /// The `FinitePSpace` view of a finite space: `FinitePSpace(domain,
    /// distribution)` for a single one, and the space itself otherwise.
    fn finite_space(&self, ps: &Expr) -> Result<FiniteSpace>;
    /// `_density` of a single finite space: keyed by elements.
    fn single_finite_density(&self, ps: &Expr) -> Result<FiniteDensity>;
    /// `ProductFinitePSpace._density`: the products of the probabilities
    /// of the elements of the spaces.
    fn product_finite_density(&self, ps: &Expr) -> Result<FiniteDensity>;
    /// `prob_of(elem)`.
    fn prob_of(&self, s: &FiniteSpace, elem: &FiniteElem) -> Result<Expr>;
    /// `FinitePSpace.compute_density(expr)`.
    fn finite_compute_density(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        expr: &Expr,
    ) -> Result<FiniteDensity>;
    /// `FinitePSpace.compute_cdf(expr)`: the cumulative probabilities of the
    /// values in increasing order.
    fn finite_compute_cdf(&self, ps: &Expr, s: &FiniteSpace, expr: &Expr) -> Result<FiniteDensity>;
    /// `FinitePSpace.compute_characteristic_function(expr)` (`cf`) and
    /// `compute_moment_generating_function(expr)`.
    fn finite_compute_transform(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        expr: &Expr,
        cf: bool,
    ) -> Result<Expr>;
    /// `FinitePSpace.compute_expectation(expr, rvs)`.
    fn finite_compute_expectation(
        &self,
        s: &FiniteSpace,
        expr: &Expr,
        rvs: Option<&[Expr]>,
    ) -> Result<Expr>;
    /// `FinitePSpace.compute_quantile(expr)`.
    fn finite_compute_quantile(&self, ps: &Expr, s: &FiniteSpace, expr: &Expr) -> Result<Expr>;
    /// `FinitePSpace.probability(condition)`.
    fn finite_probability(&self, ps: &Expr, s: &FiniteSpace, condition: &Expr) -> Result<Expr>;
    /// `FinitePSpace.conditional_space(condition)`.
    fn finite_conditional_space(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        condition: &Expr,
    ) -> Result<Expr>;
    /// `SingleFinitePSpace.compute_density(expr)` of a symbolic
    /// distribution: a Lambda of the mass function where the value is in
    /// range.
    fn symbolic_finite_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `SingleFinitePSpace.compute_expectation(expr)` of a symbolic
    /// distribution: a sum over its range.
    fn symbolic_finite_expectation(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `SingleFinitePSpace.compute_cdf(expr)` of a symbolic distribution.
    fn symbolic_finite_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr>;
    /// `SingleFinitePSpace.compute_characteristic_function(expr)` (`cf`)
    /// and `compute_moment_generating_function(expr)` of a symbolic
    /// distribution.
    fn symbolic_finite_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr>;
}

impl FrvContextInternal for crate::Context {
    fn int_range(&self, lo: i64, hi: i64) -> Vec<Expr> {
        (lo..hi).map(|i| self.int(i)).collect()
    }
    fn int_arg(&self, e: &Expr) -> Result<i64> {
        e.as_number()
            .and_then(|n| n.as_fraction())
            .filter(|(_, q)| q.is_one())
            .and_then(|(p, _)| p.to_i64())
            .ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(e)
                ))
            })
    }
    fn finite_dist_set(&self, d: &Expr) -> Result<Expr> {
        let a = d.args();
        let symbolic_set = |lo: Expr, hi: Expr| -> Result<Expr> {
            let n0 = self.set_singleton(Compound::Naturals0);
            let iv = self.interval(&lo, &hi, false, false)?;
            self.set_intersection(vec![n0, iv], true)
        };
        let items = match class(d)? {
            C::FiniteDistributionHandmade => match self.finite_dist_dict(d)? {
                DistDict::Dict(items) => items.into_iter().map(|(k, _)| k).collect(),
                DistDict::Density(_) => vec![],
            },
            C::DiscreteUniformDistribution => a.to_vec(),
            C::DieDistribution => {
                if self.finite_is_symbolic(d) {
                    return symbolic_set(self.zero(), a[0].clone());
                }
                self.int_range(1, self.int_arg(&a[0])? + 1)
            }
            C::BernoulliDistribution => vec![a[1].clone(), a[2].clone()],
            C::BinomialDistribution => {
                if self.finite_is_symbolic(d) {
                    return symbolic_set(self.zero(), a[0].clone());
                }
                match self.finite_dist_dict(d)? {
                    DistDict::Dict(items) => items.into_iter().map(|(k, _)| k).collect(),
                    DistDict::Density(_) => vec![],
                }
            }
            C::BetaBinomialDistribution => {
                if self.finite_is_symbolic(d) {
                    return symbolic_set(self.zero(), a[0].clone());
                }
                self.int_range(0, self.int_arg(&a[0])? + 1)
            }
            C::HypergeometricDistribution => {
                if self.finite_is_symbolic(d) {
                    let (lo, hi) = self.finite_low_high(d)?;
                    return symbolic_set(lo, hi);
                }
                let (big_n, m, n) = (
                    self.int_arg(&a[0])?,
                    self.int_arg(&a[1])?,
                    self.int_arg(&a[2])?,
                );
                self.int_range(0.max(n + m - big_n), n.min(m) + 1)
            }
            C::RademacherDistribution => vec![self.int(-1), self.one()],
            C::IdealSolitonDistribution | C::RobustSolitonDistribution => {
                self.int_range(1, self.int_arg(&a[0])? + 1)
            }
            c => {
                return Err(Error::NotImplemented(format!(
                    "set of {} is not implemented",
                    c.name()
                )));
            }
        };
        self.finite_set(items, true)
    }
    fn pmf_arg_check(&self, x: &Expr) -> Result<()> {
        if !(is_number(x) || matches!(x.node(), Node::Symbol(_)) || is_random(x)) {
            return Err(value_error(format!(
                "'x' expected as an argument of type 'number', 'Symbol', or 'RandomSymbol' not <class '{}'>",
                crate::order::class_name(x)
            )));
        }
        Ok(())
    }
    fn finite_dist_pmf(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        let a = d.args();
        match class(d)? {
            C::FiniteDistributionHandmade => {
                let xs = self.symbol("x");
                let mut pairs = vec![];
                for (k, v) in dict_items(&a[0]).unwrap_or_default() {
                    pairs.push((v, self.relational(Compound::Equality, &k, &xs)?));
                }
                pairs.push((self.zero(), self.boolean(true)));
                let pw = self.piecewise_new(pairs, true)?;
                self.lambda1(&xs, &pw)
            }
            C::DiscreteUniformDistribution => {
                if a.contains(x) {
                    self.rational(1, a.len() as i64)
                } else {
                    Ok(self.zero())
                }
            }
            C::BernoulliDistribution => {
                let (p, succ, fail) = (&a[0], &a[1], &a[2]);
                let both_symbols = matches!(succ.node(), Node::Symbol(_))
                    && matches!(fail.node(), Node::Symbol(_));
                let (c1, c2) = if both_symbols {
                    (self.boolean(x == succ), self.boolean(x == fail))
                } else {
                    (
                        self.relational(Compound::Equality, x, succ)?,
                        self.relational(Compound::Equality, x, fail)?,
                    )
                };
                self.piecewise_new(
                    vec![
                        (p.clone(), c1),
                        (self.sub(&self.one(), p)?, c2),
                        (self.zero(), self.boolean(true)),
                    ],
                    true,
                )
            }
            C::RademacherDistribution => {
                let k = self.stats_dummy("k", &[]);
                let c = self.and_or(
                    false,
                    vec![
                        self.relational(Compound::Equality, &k, &self.int(-1))?,
                        self.relational(Compound::Equality, &k, &self.one())?,
                    ],
                )?;
                let pw = self.piecewise_new(
                    vec![(self.rational(1, 2)?, c), (self.zero(), self.boolean(true))],
                    true,
                )?;
                let l = self.lambda1(&k, &pw)?;
                self.lambda_call1(&l, x)
            }
            c @ (C::DieDistribution | C::BinomialDistribution | C::IdealSolitonDistribution) => {
                self.pmf_arg_check(x)?;
                let _ = c;
                self.dist_closed_form(d, Form::Pdf, x)
                    .map(|r| r.expect("a pmf formula"))
            }
            C::RobustSolitonDistribution => {
                self.pmf_arg_check(x)?;
                self.robust_soliton_pmf(d, x)
            }
            c => match spec(c).and_then(|s| s.pdf.as_ref()) {
                Some(_) => self
                    .dist_closed_form(d, Form::Pdf, x)
                    .map(|r| r.expect("a pmf formula")),
                None => Err(not_implemented(format!("pmf of {}", c.name()))),
            },
        }
    }
    fn robust_soliton_pmf(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        let (k, delta, c) = (&d.args()[0], &d.args()[1], &d.args()[2]);
        let r = self.robust_soliton_r(d)?;
        let z = self.robust_soliton_z(d)?;
        let xint = super::formula::fuzzy_value(self, ask(x, Fact::Integer));
        let ge1 = self.relational(Compound::GreaterThan, x, &self.one())?;
        let lek = self.relational(Compound::LessThan, x, k)?;
        let cond1 = self.and_or(
            true,
            vec![
                self.relational(Compound::Equality, x, &self.one())?,
                xint.clone(),
            ],
        )?;
        let cond2 = self.and_or(true, vec![ge1.clone(), lek, xint])?;
        let rho = self.piecewise_new(
            vec![
                (self.div(&self.one(), k)?, cond1),
                (
                    self.div(
                        &self.one(),
                        &self.mul([x.clone(), self.sub(x, &self.one())?])?,
                    )?,
                    cond2,
                ),
                (self.zero(), self.boolean(true)),
            ],
            true,
        )?;
        let kr = self.round_half_even_expr(&self.div(k, &r)?)?;
        let cond1 = self.and_or(
            true,
            vec![
                ge1,
                self.relational(Compound::LessThan, x, &self.sub(&kr, &self.one())?)?,
            ],
        )?;
        let cond2 = self.relational(Compound::Equality, x, &kr)?;
        let lg = self.func(Func::Log, &[self.div(&r, delta)?])?;
        let tau = self.piecewise_new(
            vec![
                (self.div(&r, &self.mul([k.clone(), x.clone()])?)?, cond1),
                (self.div(&self.mul([r.clone(), lg])?, k)?, cond2),
                (self.zero(), self.boolean(true)),
            ],
            true,
        )?;
        let _ = c;
        self.div(&self.add([rho, tau])?, &z)
    }
    fn robust_soliton_r(&self, d: &Expr) -> Result<Expr> {
        let (k, delta, c) = (&d.args()[0], &d.args()[1], &d.args()[2]);
        self.mul([
            c.clone(),
            self.func(Func::Log, &[self.div(k, delta)?])?,
            self.pow(k, &self.float(0.5))?,
        ])
    }
    fn round_half_even_expr(&self, e: &Expr) -> Result<Expr> {
        let f = self.nfloat(e, 15)?;
        match f.as_number().map(|n| n.to_f64()) {
            Some(v) => {
                let r = v.round_ties_even();
                Ok(self.int(r as i64))
            }
            None => Err(Error::Type(
                "type Mul doesn't define __round__ method".into(),
            )),
        }
    }
    fn robust_soliton_z(&self, d: &Expr) -> Result<Expr> {
        let (k, delta) = (&d.args()[0], &d.args()[1]);
        let r = self.robust_soliton_r(d)?;
        let kr = self.round_half_even_expr(&self.div(k, &r)?)?;
        let n = self.int_arg(&kr)?;
        let mut z = self.zero();
        for i in 1..n {
            z = self.add([z, self.float(1.0 / i as f64)])?;
        }
        z = self.add([z, self.func(Func::Log, &[self.div(&r, delta)?])?])?;
        self.add([self.one(), self.div(&self.mul([z, r])?, k)?])
    }
    fn finite_dist_check(&self, d: &Expr) -> Result<()> {
        match class(d)? {
            C::FiniteDistributionHandmade => {
                let items = dict_items(&d.args()[0]).unwrap_or_default();
                for (_, p) in &items {
                    let c1 = self.relational(Compound::GreaterThan, p, &self.zero())?;
                    let c2 = self.relational(Compound::LessThan, p, &self.one())?;
                    let t = crate::assume::fuzzy_and([
                        super::formula::fuzzy_bool(&c1),
                        super::formula::fuzzy_bool(&c2),
                    ]);
                    if t == Some(false) {
                        return Err(value_error(
                            "Probability at a point must be between 0 and 1.",
                        ));
                    }
                }
                let val = self.add(items.iter().map(|(_, p)| p.clone()))?;
                let eq = self.relational(Compound::Equality, &val, &self.one())?;
                if eq == self.boolean(false) {
                    return Err(value_error("Total Probability must be 1."));
                }
                Ok(())
            }
            C::DiscreteUniformDistribution => {
                let a = d.args();
                let mut uniq: Vec<&Expr> = vec![];
                for x in a.iter() {
                    if !uniq.contains(&x) {
                        uniq.push(x);
                    }
                }
                if uniq.len() != a.len() {
                    let n = a.len() as i64;
                    let mut parts = vec![];
                    for u in &uniq {
                        let cnt = a.iter().filter(|x| x == u).count() as i64;
                        parts.push(format!(
                            "{}: {}",
                            crate::display::to_str(u),
                            crate::display::to_str(&self.rational(cnt, n)?)
                        ));
                    }
                    return Err(value_error(format!(
                        "Repeated args detected but set expected. For a\ndistribution having different weights for each\nitem use the following:\nS(\"FiniteRV('X', {{{}}})\")",
                        parts.join(", ")
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    fn finite_space(&self, ps: &Expr) -> Result<FiniteSpace> {
        match class(ps)? {
            C::SingleFinitePSpace => {
                let dist = &ps.args()[1];
                let density = match self.finite_dist_dict(dist)? {
                    DistDict::Dict(d) => d,
                    DistDict::Density(_) => {
                        return Err(not_implemented("Density of a symbolic finite distribution"));
                    }
                };
                Ok(FiniteSpace {
                    domain: self.pspace_domain(ps)?,
                    density,
                    by_value: true,
                })
            }
            C::ProductFinitePSpace => Ok(FiniteSpace {
                domain: self.pspace_domain(ps)?,
                density: self.product_finite_density(ps)?,
                by_value: false,
            }),
            _ => {
                let density = dict_items(&ps.args()[1]).unwrap_or_default();
                let by_value = !density.first().is_some_and(|(k, _)| {
                    matches!(k.node(), Node::Compound(Compound::FiniteSet, _))
                });
                Ok(FiniteSpace {
                    domain: ps.args()[0].clone(),
                    density,
                    by_value,
                })
            }
        }
    }
    fn single_finite_density(&self, ps: &Expr) -> Result<FiniteDensity> {
        let sym = &ps.args()[0];
        match self.finite_dist_dict(&ps.args()[1])? {
            DistDict::Dict(d) => d
                .into_iter()
                .map(|(v, p)| Ok((self.finite_elem_expr(&[(sym.clone(), v)])?, p)))
                .collect(),
            DistDict::Density(_) => {
                Err(not_implemented("Density of a symbolic finite distribution"))
            }
        }
    }
    fn product_finite_density(&self, ps: &Expr) -> Result<FiniteDensity> {
        let mut acc: Vec<(Vec<Expr>, Vec<Expr>)> = vec![(vec![], vec![])];
        for space in ps.args() {
            let dens = match class(space)? {
                C::SingleFinitePSpace => self.single_finite_density(space)?,
                C::ProductFinitePSpace => self.product_finite_density(space)?,
                _ => dict_items(&space.args()[1]).unwrap_or_default(),
            };
            let mut next = vec![];
            for (elems, probs) in &acc {
                for (e, p) in &dens {
                    let mut es = elems.clone();
                    es.push(e.clone());
                    let mut ps = probs.clone();
                    ps.push(p.clone());
                    next.push((es, ps));
                }
            }
            acc = next;
        }
        let mut d: FiniteDensity = vec![];
        for (elems, probs) in acc {
            let mut items = vec![];
            for e in elems {
                items.extend(e.args().iter().cloned());
            }
            let elem = self.finite_set(items, true)?;
            let prob = self.mul(probs)?;
            d_insert(&mut d, elem, prob, self)?;
        }
        Ok(d)
    }
    fn prob_of(&self, s: &FiniteSpace, elem: &FiniteElem) -> Result<Expr> {
        let key = if s.by_value {
            elem[0].1.clone()
        } else {
            self.finite_elem_expr(elem)?
        };
        Ok(s.density
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(|| self.zero(), |(_, v)| v.clone()))
    }
    fn finite_compute_density(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        expr: &Expr,
    ) -> Result<FiniteDensity> {
        let values = self.pspace_values(ps)?;
        let expr = self.rv_subs(expr, Some(&values))?;
        let mut d: FiniteDensity = vec![];
        for elem in self.finite_domain_elements(&s.domain)? {
            let val = self.xreplace_map(&expr, &elem)?;
            let prob = self.prob_of(s, &elem)?;
            d_insert(&mut d, val, prob, self)?;
        }
        Ok(d)
    }
    fn finite_compute_cdf(&self, ps: &Expr, s: &FiniteSpace, expr: &Expr) -> Result<FiniteDensity> {
        let mut d = self.finite_compute_density(ps, s, expr)?;
        let mut err = None;
        d.sort_by(
            |(a, _), (b, _)| match self.relational(Compound::StrictLessThan, a, b) {
                Ok(r) if r == self.boolean(true) => std::cmp::Ordering::Less,
                Ok(r) if r == self.boolean(false) => {
                    if a == b {
                        std::cmp::Ordering::Equal
                    } else {
                        std::cmp::Ordering::Greater
                    }
                }
                Ok(_) => {
                    err = Some(Error::Type(
                        "cannot determine truth value of Relational".into(),
                    ));
                    std::cmp::Ordering::Equal
                }
                Err(e) => {
                    err = Some(e);
                    std::cmp::Ordering::Equal
                }
            },
        );
        if let Some(e) = err {
            return Err(e);
        }
        let mut cum = self.zero();
        let mut out = vec![];
        for (k, p) in d {
            cum = self.add([cum, p])?;
            out.push((k, cum.clone()));
        }
        Ok(out)
    }
    fn finite_compute_transform(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        expr: &Expr,
        cf: bool,
    ) -> Result<Expr> {
        let d = self.finite_compute_density(ps, s, expr)?;
        let t = self.real_dummy("t");
        let mut terms = vec![];
        for (k, v) in d {
            let kt = self.mul([k, t.clone()])?;
            let arg = if cf {
                self.mul([self.special(Special::ImaginaryUnit), kt])?
            } else {
                kt
            };
            terms.push(self.mul([self.func(Func::Exp, &[arg])?, v])?);
        }
        let sum = self.add(terms)?;
        self.lambda1(&t, &sum)
    }
    fn finite_compute_expectation(
        &self,
        s: &FiniteSpace,
        expr: &Expr,
        rvs: Option<&[Expr]>,
    ) -> Result<Expr> {
        let expr = self.rv_subs(expr, rvs)?;
        let elems = self.finite_domain_elements(&s.domain)?;
        let relational = matches!(expr.node(), Node::Compound(k, _) if k.is_relational());
        let mut total = self.zero();
        for elem in &elems {
            let prob = self.prob_of(s, elem)?;
            let (val, cond) = if relational {
                (elem[0].1.clone(), self.xreplace_map(&expr, elem)?)
            } else {
                (self.xreplace_map(&expr, elem)?, self.boolean(true))
            };
            let term = self.piecewise_new(
                vec![
                    (self.mul([prob, val])?, cond),
                    (self.zero(), self.boolean(true)),
                ],
                true,
            )?;
            total = self.add([total, term])?;
        }
        Ok(total)
    }
    fn finite_compute_quantile(&self, ps: &Expr, s: &FiniteSpace, expr: &Expr) -> Result<Expr> {
        let cdf = self.finite_compute_cdf(ps, s, expr)?;
        let p = self.real_dummy("p");
        let low = self.relational(Compound::StrictLessThan, &p, &self.zero())?;
        let high = self.relational(Compound::StrictGreaterThan, &p, &self.one())?;
        let mut pairs = vec![(
            self.special(Special::NaN),
            self.and_or(false, vec![low, high])?,
        )];
        for (k, v) in cdf {
            pairs.push((k, self.relational(Compound::LessThan, &p, &v)?));
        }
        let pw = self.piecewise_new(pairs, true)?;
        self.lambda1(&p, &pw)
    }
    fn finite_probability(&self, ps: &Expr, s: &FiniteSpace, condition: &Expr) -> Result<Expr> {
        let cond_symbols: Vec<Expr> = random_symbols(condition)
            .iter()
            .map(|rv| rv_symbol(rv).clone())
            .collect();
        let cond = self.rv_subs(condition, None)?;
        let symbols = self.domain_symbols(&s.domain)?;
        let foreign: Vec<&Expr> = cond_symbols
            .iter()
            .filter(|x| !symbols.contains(x))
            .collect();
        if !foreign.is_empty() {
            let names: Vec<String> = foreign.iter().map(|x| crate::display::to_str(x)).collect();
            return Err(value_error(format!(
                "Cannot compare foreign random symbols, frozenset({{{}}})",
                names.join(", ")
            )));
        }
        let _ = ps;
        if let Node::Compound(k, a) = condition.node() {
            if k.is_relational() {
                let domain_fs = self.free_symbols(&s.domain);
                let fs = self.free_symbols(&cond);
                if !fs.iter().all(|x| domain_fs.contains(x)) {
                    let rv = if matches!(a[1].node(), Node::Symbol(_)) {
                        &a[0]
                    } else {
                        &a[1]
                    };
                    let mut total = self.zero();
                    for elem in self.finite_domain_elements(&s.domain)? {
                        let c = self.subs(condition, rv, &elem[0].1)?;
                        let term = self.piecewise_new(
                            vec![
                                (self.prob_of(s, &elem)?, c),
                                (self.zero(), self.boolean(true)),
                            ],
                            true,
                        )?;
                        total = self.add([total, term])?;
                    }
                    return Ok(total);
                }
            }
        }
        let domain = self.stats_new(
            C::ConditionalFiniteDomain,
            vec![s.domain.clone(), condition.clone()],
        )?;
        let mut total = self.zero();
        for elem in self.finite_domain_elements(&domain)? {
            total = self.add([total, self.prob_of(s, &elem)?])?;
        }
        Ok(total)
    }
    fn finite_conditional_space(
        &self,
        ps: &Expr,
        s: &FiniteSpace,
        condition: &Expr,
    ) -> Result<Expr> {
        let domain = self.stats_new(
            C::ConditionalFiniteDomain,
            vec![s.domain.clone(), condition.clone()],
        )?;
        let prob = self.finite_probability(ps, s, condition)?;
        // `self._density`: keyed by elements for a single space.
        let density = match class(ps)? {
            C::SingleFinitePSpace => self.single_finite_density(ps)?,
            _ => s.density.clone(),
        };
        let mut out = vec![];
        for (key, val) in density {
            let elem: FiniteElem = if matches!(key.node(), Node::Compound(Compound::FiniteSet, _)) {
                key.args()
                    .iter()
                    .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                    .collect()
            } else {
                vec![]
            };
            let keep = if class(&domain)? == C::ConditionalFiniteDomain {
                self.finite_domain_test(&domain, &elem)?
            } else {
                true
            };
            if keep {
                out.push((key, self.div(&val, &prob)?));
            }
        }
        let dict = build_dict(self, out)?;
        self.stats_new(C::FinitePSpace, vec![domain, dict])
    }
    fn symbolic_finite_density(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let dist = &ps.args()[1];
        let rv = random_symbols(expr)
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let k = self.stats_dummy("k", &[(Fact::Integer, true)]);
        let cond = if matches!(expr.node(), Node::Compound(c, _) if c.is_relational()) {
            self.subs(expr, &rv, &k)?
        } else {
            self.boolean(true)
        };
        let (low, high) = self.finite_low_high(dist)?;
        let range = self.and_or(
            true,
            vec![
                self.relational(Compound::GreaterThan, &k, &low)?,
                self.relational(Compound::LessThan, &k, &high)?,
                cond,
            ],
        )?;
        let pmf = self.finite_dist_pmf(dist, &k)?;
        let pw = self.piecewise_new(vec![(pmf, range), (self.zero(), self.boolean(true))], true)?;
        self.lambda1(&k, &pw)
    }
    fn symbolic_finite_expectation(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let dist = &ps.args()[1];
        let rv = random_symbols(expr)
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let k = self.stats_dummy("k", &[(Fact::Integer, true)]);
        let expr = self.subs(expr, &rv, &k)?;
        let is_cond = matches!(expr.node(), Node::Compound(c, _) if c.is_relational());
        let cond = if is_cond {
            expr.clone()
        } else {
            self.boolean(true)
        };
        let pmf = self.finite_dist_pmf(dist, &k)?;
        let func = if cond != self.boolean(true) {
            self.mul([pmf, k.clone()])?
        } else {
            self.mul([pmf, expr])?
        };
        let pw = self.piecewise_new(vec![(func, cond), (self.zero(), self.boolean(true))], true)?;
        let (low, high) = self.finite_low_high(dist)?;
        let s = self.limits_new(Compound::Sum, &pw, &[self.tuple_(vec![k, low, high])], 1)?;
        self.doit(&s)
    }
    fn symbolic_finite_cdf(&self, ps: &Expr, expr: &Expr) -> Result<Expr> {
        let d = self.symbolic_finite_density(ps, expr)?;
        let k = self.stats_dummy("k", &[]);
        let ki = self.stats_dummy("ki", &[]);
        let (low, _) = self.finite_low_high(&ps.args()[1])?;
        let s = self.limits_new(
            Compound::Sum,
            &self.lambda_call1(&d, &ki)?,
            &[self.tuple_(vec![ki, low, k.clone()])],
            1,
        )?;
        self.lambda1(&k, &s)
    }
    fn symbolic_finite_transform(&self, ps: &Expr, expr: &Expr, cf: bool) -> Result<Expr> {
        let d = self.symbolic_finite_density(ps, expr)?;
        let t = self.real_dummy("t");
        let ki = self.stats_dummy("ki", &[]);
        let kt = self.mul([ki.clone(), t.clone()])?;
        let arg = if cf {
            self.mul([self.special(Special::ImaginaryUnit), kt])?
        } else {
            kt
        };
        let f = self.mul([self.lambda_call1(&d, &ki)?, self.func(Func::Exp, &[arg])?])?;
        let (low, high) = self.finite_low_high(&ps.args()[1])?;
        let s = self.limits_new(Compound::Sum, &f, &[self.tuple_(vec![ki, low, high])], 1)?;
        self.lambda1(&t, &s)
    }
}

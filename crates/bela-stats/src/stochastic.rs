//! Stochastic processes (`sympy/stats/stochastic_process_types.py`): their
//! random indexed symbols, the substitution of a process's values by
//! equivalent simple random variables (`_SubstituteRV`), and the queries
//! of the Bernoulli process and the counting processes (Poisson, Wiener
//! and gamma).
use crate::prelude::RootContext;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::symbolic::StatsHints;
use super::{StatsClass, class_of, is_random, random_symbols, rv_pspace, value_error};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::function::FunctionHead;

use StatsClass as C;

/// `(key, value)` pairs, in order.
type Pairs = Vec<(Expr, Expr)>;

fn class(e: &Expr) -> Result<StatsClass> {
    class_of(e).ok_or_else(|| Error::Type(format!("{e} is not a stochastic process")))
}

/// Whether a process is indexed by discrete time (`[]` indexing).
fn discrete_time(c: StatsClass) -> bool {
    matches!(
        c,
        C::DiscreteTimeStochasticProcess | C::DiscreteMarkovChain | C::BernoulliProcess
    )
}

/// Whether a process is indexed by continuous time (`()` calling).
fn continuous_time(c: StatsClass) -> bool {
    matches!(
        c,
        C::ContinuousTimeStochasticProcess
            | C::ContinuousMarkovChain
            | C::CountingProcess
            | C::PoissonProcess
            | C::WienerProcess
            | C::GammaProcess
    )
}

fn is_ris(e: &Expr) -> bool {
    class_of(e) == Some(C::RandomIndexedSymbol)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait StochasticContext {
    /// `process.index_set`.
    fn process_index_set(&self, p: &Expr) -> Result<Expr>;
    /// `process.distribution(key)` of the processes whose values have a
    /// distribution.
    fn process_distribution(&self, p: &Expr, key: &Expr) -> Result<Expr>;
    /// `process[time]` (discrete time) or `process(time)` (continuous):
    /// the random indexed symbol of the value at `time`.
    fn process_at(&self, p: &Expr, time: &Expr, call: bool) -> Result<Expr>;
    /// `rv.key` of a random indexed symbol: its index, or its time.
    fn ris_key(&self, rv: &Expr) -> Option<Expr>;
    /// `process.simple_rv(rv)`.
    fn process_simple_rv(&self, rv: &Expr) -> Result<Expr>;
    /// `process.density(x)`.
    fn process_density_pub(&self, p: &Expr, x: &Expr) -> Result<Expr>;
    /// `process.joint_distribution(*args)`.
    fn process_joint_distribution(&self, p: &Expr, args: &[Expr]) -> Result<Expr>;
    /// `process.expectation(expr, condition, evaluate)`.
    fn process_expectation(
        &self,
        p: &Expr,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `process.probability(condition, given, evaluate)`.
    fn process_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `process.state_space`.
    fn process_state_space(&self, p: &Expr) -> Result<Expr>;
}

impl StochasticContext for crate::Context {
    fn process_index_set(&self, p: &Expr) -> Result<Expr> {
        let c = class(p)?;
        if discrete_time(c) {
            return Ok(self.set_singleton(Compound::Naturals0));
        }
        if matches!(
            c,
            C::ContinuousTimeStochasticProcess | C::ContinuousMarkovChain
        ) {
            return Ok(self.set_singleton(Compound::Reals));
        }
        if continuous_time(c) {
            let oo = self.special(Special::Infinity);
            return self.interval(&self.zero(), &oo, false, false);
        }
        Ok(self.set_singleton(Compound::Reals))
    }
    fn process_distribution(&self, p: &Expr, key: &Expr) -> Result<Expr> {
        let a = p.args();
        match class(p)? {
            C::BernoulliProcess => self.stats_new(
                C::BernoulliDistribution,
                vec![a[1].clone(), a[2].clone(), a[3].clone()],
            ),
            C::PoissonProcess => self.stats_new(
                C::PoissonDistribution,
                vec![self.mul([a[1].clone(), key.clone()])?],
            ),
            C::WienerProcess => {
                self.stats_new(C::NormalDistribution, vec![self.zero(), self.sqrt(key)?])
            }
            C::GammaProcess => self.stats_new(
                C::GammaDistribution,
                vec![
                    self.mul([a[2].clone(), key.clone()])?,
                    self.div(&self.one(), &a[1])?,
                ],
            ),
            _ => Ok(self.stats_raw(C::Distribution, vec![])),
        }
    }
    fn process_at(&self, p: &Expr, time: &Expr, call: bool) -> Result<Expr> {
        let c = class(p)?;
        if call && !continuous_time(c) {
            return Err(Error::NotImplemented(
                "Use [] for indexing discrete time stochastic process.".into(),
            ));
        }
        if !call && !discrete_time(c) {
            return Err(Error::NotImplemented(
                "Use () for indexing continuous time stochastic process.".into(),
            ));
        }
        let symbol = &p.args()[0];
        let is_symbol = matches!(time.node(), Node::Symbol(_)) || super::is_random_symbol(time);
        if !is_symbol {
            let index_set = self.process_index_set(p)?;
            if self.set_contains(&index_set, time)? != self.boolean(true) {
                return Err(Error::Index(format!(
                    "{} is not in the index set of {}",
                    crate::display::to_str(time),
                    crate::display::to_str(symbol)
                )));
            }
        }
        let obj = if call {
            let name = match symbol.node() {
                Node::Symbol(s) => s.name().to_string(),
                _ => crate::display::to_str(symbol),
            };
            let given = match symbol.node() {
                Node::Symbol(s) => s.given().to_vec(),
                _ => vec![],
            };
            let head = FunctionHead::undefined(&name, &given)?;
            self.apply(&head, std::slice::from_ref(time))?
        } else {
            self.indexed(symbol, time)?
        };
        let dist = self.process_distribution(p, time)?;
        let ps = self.stats_new(C::StochasticPSpace, vec![symbol.clone(), p.clone(), dist])?;
        self.stats_new(C::RandomIndexedSymbol, vec![obj, ps])
    }
    fn ris_key(&self, rv: &Expr) -> Option<Expr> {
        crate::metadata::ris_key(rv)
    }
    fn process_simple_rv(&self, rv: &Expr) -> Result<Expr> {
        self.simple_rv(rv)
    }
    fn process_density_pub(&self, p: &Expr, x: &Expr) -> Result<Expr> {
        self.process_density(p, x)
    }
    fn process_joint_distribution(&self, p: &Expr, args: &[Expr]) -> Result<Expr> {
        let mut rvs = vec![];
        let discrete = class(p)? == C::BernoulliProcess
            || self.set_is_subset(
                &self.process_index_set(p)?,
                &self.set_singleton(Compound::Integers),
            )? == Some(true);
        for a in args {
            if a.as_number().is_some() {
                rvs.push(self.process_at(p, a, !discrete)?);
            } else if is_ris(a) {
                rvs.push(a.clone());
            } else {
                return Err(value_error(format!(
                    "Expected a RandomIndexedSymbol or key not  {}",
                    crate::order::class_name(a)
                )));
            }
        }
        let dist0 = self.pspace_distribution(rv_pspace(&rvs[0]))?;
        if dist0 == self.stats_raw(C::Distribution, vec![]) {
            return self.stats_new(C::JointDistribution, rvs);
        }
        let mut factors = vec![];
        for rv in &rvs {
            factors.push(self.process_density(&self.ris_process(rv), rv)?);
        }
        let density = self.lambda_new(&self.tuple_(rvs), &self.mul(factors)?)?;
        self.stats_new(C::JointDistributionHandmade, vec![density])
    }
    fn process_expectation(
        &self,
        p: &Expr,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        match class(p)? {
            C::DiscreteMarkovChain | C::ContinuousMarkovChain => {
                self.markov_expectation(p, expr, condition, evaluate)
            }
            C::BernoulliProcess => self.subst_expectation(expr, condition, evaluate),
            C::PoissonProcess | C::WienerProcess | C::GammaProcess | C::CountingProcess => {
                self.counting_expectation(expr, condition, evaluate)
            }
            c => Err(Error::NotImplemented(format!(
                "expectations of {} are not implemented in bela",
                c.name()
            ))),
        }
    }
    fn process_probability(
        &self,
        p: &Expr,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        match class(p)? {
            C::DiscreteMarkovChain | C::ContinuousMarkovChain => {
                self.markov_probability(p, condition, given, evaluate)
            }
            C::BernoulliProcess => self.subst_probability(condition, given, evaluate),
            C::PoissonProcess | C::WienerProcess | C::GammaProcess | C::CountingProcess => {
                self.counting_probability(condition, given, evaluate)
            }
            c => Err(Error::NotImplemented(format!(
                "probabilities of {} are not implemented in bela",
                c.name()
            ))),
        }
    }
    fn process_state_space(&self, p: &Expr) -> Result<Expr> {
        let a = p.args();
        let oo = self.special(Special::Infinity);
        match class(p)? {
            C::BernoulliProcess => self.finite_set(vec![a[2].clone(), a[3].clone()], true),
            C::PoissonProcess => Ok(self.set_singleton(Compound::Naturals0)),
            C::WienerProcess => Ok(self.set_singleton(Compound::Reals)),
            C::GammaProcess => self.interval(&self.zero(), &oo, false, false),
            _ => {
                let s = &a[1];
                if crate::set_node::is_set(s) {
                    Ok(s.clone())
                } else {
                    self.finite_set(s.args().to_vec(), true)
                }
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait StochasticContextInternal {
    /// The process of a random indexed symbol.
    fn ris_process(&self, rv: &Expr) -> Expr;
    /// `process.simple_rv(rv)`: a simple random variable with the
    /// distribution of the value `rv`.
    fn simple_rv(&self, rv: &Expr) -> Result<Expr>;
    /// `process.density(x)` of a value of the process.
    fn process_density(&self, p: &Expr, x: &Expr) -> Result<Expr>;
    /// `_SubstituteRV._rvindexed_subs`: the random indexed symbols of `e`
    /// by their simple random variables.
    fn rvindexed_subs(&self, e: &Expr) -> Result<Expr>;
    /// `_SubstituteRV._expectation(expr, condition, evaluate)`.
    fn subst_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `_SubstituteRV._probability(condition, given, evaluate)`.
    fn subst_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// The arguments of an And or Or, or the condition itself.
    fn cond_args(c: &Expr) -> Vec<Expr>;
    /// `get_timerv_swaps(expr, condition)`: the intervals of the times of
    /// the random indexed symbols, and the symbols at the lengths of the
    /// intervals.
    fn get_timerv_swaps(&self, expr: &Expr, condition: &Expr) -> Result<(Vec<Expr>, Pairs)>;
    /// Whether the intervals don't overlap (one of them, or all pairs
    /// disjoint).
    fn disjoint_intervals(&self, intervals: &[Expr]) -> Result<bool>;
    /// `expr.subs(rv_swap)`.
    fn apply_swaps(&self, e: &Expr, swaps: &[(Expr, Expr)]) -> Result<Expr>;
    /// `CountingProcess.expectation(expr, condition, evaluate)`.
    fn counting_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `CountingProcess._solve_argwith_tworvs(arg)`.
    fn solve_argwith_tworvs(&self, arg: &Expr) -> Result<Expr>;
    /// `CountingProcess._solve_numerical(condition, given)`.
    fn solve_numerical(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr>;
    /// `CountingProcess.probability(condition, given, evaluate)`.
    fn counting_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr>;
    /// `Probability(...).doit()` and `Expectation(...).doit()` of an
    /// expression with random indexed symbols: the process's query.
    fn stochastic_query(
        &self,
        e: &Expr,
        given: Option<&Expr>,
        probability: bool,
        hints: StatsHints,
    ) -> Result<Expr>;
    /// The facts of the symbol of a process (for its function head).
    #[allow(dead_code)]
    fn symbol_facts(&self, s: &Expr) -> Vec<(Fact, bool)>;
}

impl StochasticContextInternal for crate::Context {
    fn ris_process(&self, rv: &Expr) -> Expr {
        rv_pspace(rv).args()[1].clone()
    }
    fn simple_rv(&self, rv: &Expr) -> Result<Expr> {
        let p = self.ris_process(rv);
        let name = self.symbol(&crate::display::to_str(&rv.args()[0]));
        let key = self
            .ris_key(rv)
            .ok_or_else(|| Error::Type("no key".into()))?;
        let a = p.args();
        let (c, args) = match class(&p)? {
            C::BernoulliProcess => (
                C::BernoulliDistribution,
                vec![a[1].clone(), a[2].clone(), a[3].clone()],
            ),
            C::PoissonProcess => (C::PoissonDistribution, vec![self.mul([a[1].clone(), key])?]),
            C::WienerProcess => (C::NormalDistribution, vec![self.zero(), self.sqrt(&key)?]),
            C::GammaProcess => (
                C::GammaDistribution,
                vec![
                    self.mul([a[2].clone(), key])?,
                    self.div(&self.one(), &a[1])?,
                ],
            ),
            c => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'simple_rv'",
                    c.name()
                )));
            }
        };
        self.stats_rv(&name, c, args, true)
    }
    fn process_density(&self, p: &Expr, x: &Expr) -> Result<Expr> {
        let a = p.args();
        let key = || self.ris_key(x).ok_or_else(|| Error::Type("no key".into()));
        match class(p)? {
            C::BernoulliProcess => self.piecewise_new(
                vec![
                    (a[1].clone(), self.relational(Compound::Equality, x, &a[2])?),
                    (
                        self.sub(&self.one(), &a[1])?,
                        self.relational(Compound::Equality, x, &a[3])?,
                    ),
                    (self.zero(), self.boolean(true)),
                ],
                true,
            ),
            C::PoissonProcess => super::formula::eval_str(
                self,
                "(lamda*k)**x / factorial(x) * exp(-(lamda*k))",
                &[("lamda", a[1].clone()), ("k", key()?), ("x", x.clone())],
            ),
            C::WienerProcess => super::formula::eval_str(
                self,
                "exp(-x**2/(2*k)) / (sqrt(2*pi)*sqrt(k))",
                &[("k", key()?), ("x", x.clone())],
            ),
            C::GammaProcess => super::formula::eval_str(
                self,
                "x**(g*k - 1) * exp(-x/(1/l)) / (gamma(g*k)*(1/l)**(g*k))",
                &[
                    ("g", a[2].clone()),
                    ("l", a[1].clone()),
                    ("k", key()?),
                    ("x", x.clone()),
                ],
            ),
            _ => Ok(self.stats_raw(C::Density, vec![])),
        }
    }
    fn rvindexed_subs(&self, e: &Expr) -> Result<Expr> {
        let mut r = e.clone();
        for rv in random_symbols(e) {
            if is_ris(&rv) {
                let new = self.simple_rv(&rv)?;
                r = self.subs(&r, &rv, &new)?;
            }
        }
        Ok(r)
    }
    fn subst_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let new_expr = self.rvindexed_subs(expr)?;
        let new_cond = condition.map(|c| self.rvindexed_subs(c)).transpose()?;
        if !is_random(&new_expr) {
            return Ok(new_expr);
        }
        let ps = self.stats_pspace(&new_expr)?;
        let new_expr = match &new_cond {
            Some(c) => self.stats_given(&new_expr, Some(c))?,
            None => new_expr,
        };
        if let Node::Add(_) = new_expr.node() {
            let terms = crate::order::sympy_args(&new_expr)
                .iter()
                .map(|a| self.pspace_compute_expectation(&ps, a, None, evaluate))
                .collect::<Result<Vec<_>>>()?;
            return self.add(terms);
        }
        self.pspace_compute_expectation(&ps, &new_expr, None, evaluate)
    }
    fn subst_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let new_cond = self.rvindexed_subs(condition)?;
        let new_given = given.map(|c| self.rvindexed_subs(c)).transpose()?;
        if let Some(g) = new_given.as_ref().filter(|g| super::is_random_symbol(g)) {
            let condrv = random_symbols(&new_cond);
            if condrv.len() == 1 && condrv[0] == *g {
                let p = self.subst_probability(&new_cond, None, true)?;
                return self.stats_new(C::BernoulliDistribution, vec![p, self.zero(), self.one()]);
            }
            for rv in &condrv {
                if self.stats_dependent(rv, g)? {
                    return self.probability_node(&new_cond, Some(g));
                }
            }
            return self.subst_probability(&new_cond, None, true);
        }
        let is_bool = |e: &Expr| match e.node() {
            Node::Compound(k, _) => k.is_boolean(),
            Node::Special(s) => s.is_boolean(),
            _ => false,
        };
        if let Some(g) = &new_given {
            if !is_bool(g) {
                return Err(value_error(format!(
                    "{} is not a relational or combination of relationals",
                    crate::display::to_str(g)
                )));
            }
        }
        let f = self.boolean(false);
        if new_given.as_ref() == Some(&f) || new_cond == f {
            return Ok(self.zero());
        }
        if new_cond == self.boolean(true) {
            return Ok(self.one());
        }
        if !is_bool(&new_cond) {
            return Err(value_error(format!(
                "{} is not a relational or combination of relationals",
                crate::display::to_str(&new_cond)
            )));
        }
        if let Some(g) = &new_given {
            let c = self.stats_given(&new_cond, Some(g))?;
            return self.subst_probability(&c, None, true);
        }
        let ps = self.stats_pspace(&new_cond)?;
        let r = self.pspace_probability(&ps, &new_cond)?;
        if evaluate { self.doit(&r) } else { Ok(r) }
    }
    fn cond_args(c: &Expr) -> Vec<Expr> {
        match c.node() {
            Node::Compound(Compound::And | Compound::Or, a) => a.to_vec(),
            _ => vec![c.clone()],
        }
    }
    fn get_timerv_swaps(&self, expr: &Expr, condition: &Expr) -> Result<(Vec<Expr>, Pairs)> {
        let is_bool = matches!(condition.node(), Node::Compound(k, _) if k.is_boolean())
            || matches!(condition.node(), Node::Special(s) if s.is_boolean());
        if !is_bool {
            return Err(value_error(format!(
                "{} is not a relational or combination of relationals",
                crate::display::to_str(condition)
            )));
        }
        let syms: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(expr))
            .into_iter()
            .filter(is_ris)
            .collect();
        let given_args = Self::cond_args(condition);
        let mut swaps = vec![];
        let mut intervals = vec![];
        for sym in &syms {
            let Some(key) = self.ris_key(sym) else {
                continue;
            };
            for arg in &given_args {
                let has = crate::traverse::post_order(std::slice::from_ref(arg)).contains(&key);
                if has && matches!(key.node(), Node::Symbol(_)) {
                    let intv = arg.args()[1].clone();
                    let mut diff = self.sub(&self.set_sup(&intv)?, &self.set_inf(&intv)?)?;
                    if diff == self.special(Special::Infinity) {
                        return Err(value_error(format!(
                            "{} should have finite bounds",
                            crate::display::to_str(&sym.args()[0])
                        )));
                    } else if diff.is_zero() {
                        diff = self.set_sup(&intv)?;
                    }
                    let new = self.subs(sym, &key, &diff)?;
                    swaps.push((sym.clone(), new));
                    intervals.push(intv);
                }
            }
        }
        Ok((intervals, swaps))
    }
    fn disjoint_intervals(&self, intervals: &[Expr]) -> Result<bool> {
        if intervals.len() == 1 {
            return Ok(true);
        }
        for i in 0..intervals.len() {
            for j in i + 1..intervals.len() {
                let x =
                    self.set_intersection(vec![intervals[i].clone(), intervals[j].clone()], true)?;
                if !matches!(x.node(), Node::Compound(Compound::EmptySet, _)) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    fn apply_swaps(&self, e: &Expr, swaps: &[(Expr, Expr)]) -> Result<Expr> {
        let mut r = e.clone();
        for (a, b) in swaps {
            r = self.subs(&r, a, b)?;
        }
        Ok(r)
    }
    fn counting_expectation(
        &self,
        expr: &Expr,
        condition: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let mut expr = expr.clone();
        if let Some(c) = condition {
            let (intervals, swaps) = self.get_timerv_swaps(&expr, c)?;
            if self.disjoint_intervals(&intervals)? {
                if let Node::Add(_) = expr.node() {
                    let terms = crate::order::sympy_args(&expr)
                        .iter()
                        .map(|a| self.counting_expectation(a, condition, true))
                        .collect::<Result<Vec<_>>>()?;
                    return self.add(terms);
                }
                expr = self.apply_swaps(&expr, &swaps)?;
            } else {
                return self.expectation_node(&expr, Some(c));
            }
        }
        self.subst_expectation(&expr, None, evaluate)
    }
    fn solve_argwith_tworvs(&self, arg: &Expr) -> Result<Expr> {
        let Node::Compound(k, a) = arg.node() else {
            return Err(Error::Type("a relational expected".into()));
        };
        let (k0, k1) = (
            self.ris_key(&a[0])
                .ok_or_else(|| Error::Type("no key".into()))?,
            self.ris_key(&a[1])
                .ok_or_else(|| Error::Type("no key".into()))?,
        );
        let ge = self.relational(Compound::GreaterThan, &k0, &k1)?;
        let (diff, rv) = if ge == self.boolean(true) || *k == Compound::Equality {
            (self.func(Func::Abs, &[self.sub(&k0, &k1)?])?, a[0].clone())
        } else {
            (self.sub(&k1, &k0)?, a[1].clone())
        };
        let at = self.process_at(&self.ris_process(&rv), &diff, true)?;
        self.relational(*k, &at, &self.zero())
    }
    fn solve_numerical(&self, condition: &Expr, given: Option<&Expr>) -> Result<Expr> {
        let mut args_list = match condition.node() {
            Node::Compound(Compound::And, a) => a.to_vec(),
            _ => vec![condition.clone()],
        };
        if let Some(g) = given {
            match g.node() {
                Node::Compound(Compound::And, a) => args_list.extend(a.iter().cloned()),
                _ => args_list.push(g.clone()),
            }
        }
        let key_of = |e: &Expr| -> Result<Expr> {
            self.ris_key(&e.args()[0])
                .ok_or_else(|| Error::Type("no key".into()))
        };
        // sorted by the times (numbers)
        let mut keyed = vec![];
        for a in args_list {
            let k = key_of(&a)?;
            let v = self
                .nfloat(&k, 15)?
                .as_number()
                .map(|n| n.to_f64())
                .unwrap_or(0.0);
            keyed.push((v, a));
        }
        keyed.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
        let args_list: Vec<Expr> = keyed.into_iter().map(|(_, a)| a).collect();
        let cond_args = match condition.node() {
            Node::Compound(Compound::And, a) => a.to_vec(),
            _ => vec![condition.clone()],
        };
        let mut result = vec![];
        let first = &args_list[0];
        let two_rvs = is_random(&first.args()[0]) && is_random(&first.args()[1]);
        if cond_args.contains(first) && !two_rvs {
            result.push(self.subst_probability(first, None, true)?);
        }
        if two_rvs {
            let arg = self.solve_argwith_tworvs(first)?;
            result.push(self.subst_probability(&arg, None, true)?);
        }
        for i in 0..args_list.len().saturating_sub(1) {
            let (curr, nex) = (&args_list[i], &args_list[i + 1]);
            let diff = self.sub(&key_of(nex)?, &key_of(curr)?)?;
            let process = self.ris_process(&curr.args()[0]);
            let mut working = self.process_state_space(&process)?;
            let gt =
                self.relational(Compound::StrictGreaterThan, &curr.args()[1], &nex.args()[1])?;
            if gt == self.boolean(true) {
                result.push(self.zero());
                break;
            }
            let ceq = matches!(curr.node(), Node::Compound(Compound::Equality, _));
            let neq = matches!(nex.node(), Node::Compound(Compound::Equality, _));
            let oo = self.special(Special::Infinity);
            let cset = if ceq {
                self.interval(&curr.args()[1], &oo, true, false)?
            } else {
                self.as_set(curr)?
            };
            working = self.set_intersection(vec![working, cset], true)?;
            let nset = if neq {
                self.interval(&self.neg(&oo)?, &nex.args()[1], false, false)?
            } else {
                self.as_set(nex)?
            };
            working = self.set_intersection(vec![working, nset], true)?;
            let at = self.process_at(&process, &diff, true)?;
            if matches!(working.node(), Node::Compound(Compound::EmptySet, _)) {
                let rv = self.relational(Compound::Equality, &at, &self.zero())?;
                result.push(self.subst_probability(&rv, None, true)?);
            } else if self.set_is_finite_set(&working)? == Some(true) {
                let n = self.set_elements(&working)?.len() as i64;
                if ceq && neq {
                    let rv = self.relational(Compound::Equality, &at, &self.int(n))?;
                    result.push(self.subst_probability(&rv, None, true)?);
                } else if ceq ^ neq {
                    let mut terms = vec![];
                    for x in 0..n {
                        let rv = self.relational(Compound::Equality, &at, &self.int(x))?;
                        terms.push(self.subst_probability(&rv, None, true)?);
                    }
                    result.push(self.add(terms)?);
                } else {
                    let mut terms = vec![];
                    for x in 0..n {
                        let rv = self.relational(Compound::Equality, &at, &self.int(x))?;
                        terms.push(
                            self.mul([self.int(n - x), self.subst_probability(&rv, None, true)?])?,
                        );
                    }
                    result.push(self.add(terms)?);
                }
            } else {
                let width = self.sub(&self.set_sup(&working)?, &self.set_inf(&working)?)?;
                let rv = self.relational(Compound::LessThan, &at, &width)?;
                result.push(self.subst_probability(&rv, None, true)?);
            }
        }
        self.mul(result)
    }
    fn counting_probability(
        &self,
        condition: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Expr> {
        let cond_args = Self::cond_args(condition);
        let numeric = |args: &[Expr]| -> bool {
            args.iter().all(|a| {
                a.args()
                    .first()
                    .and_then(|r| self.ris_key(r))
                    .is_some_and(|k| crate::assume::is_number(&k))
            })
        };
        let check_numeric = numeric(&cond_args);
        let mut condition = condition.clone();
        if let Some(g) = given {
            let given_args = Self::cond_args(g);
            let has_contains = crate::traverse::post_order(std::slice::from_ref(g))
                .iter()
                .any(|n| matches!(n.node(), Node::Compound(Compound::Contains, _)));
            if check_numeric && !has_contains {
                let mut res = vec![];
                if let Node::Compound(Compound::Or, a) = condition.node() {
                    let terms = a
                        .iter()
                        .map(|x| self.solve_numerical(x, Some(g)))
                        .collect::<Result<Vec<_>>>()?;
                    res.push(self.add(terms)?);
                }
                if let Node::Compound(Compound::Or, a) = g.node() {
                    let terms = a
                        .iter()
                        .map(|x| self.solve_numerical(&condition, Some(x)))
                        .collect::<Result<Vec<_>>>()?;
                    res.push(self.add(terms)?);
                }
                if !res.is_empty() {
                    return self.add(res);
                }
                return self.solve_numerical(&condition, Some(g));
            }
            let all_contains = given_args.iter().all(|a| {
                crate::traverse::post_order(std::slice::from_ref(a))
                    .iter()
                    .any(|n| matches!(n.node(), Node::Compound(Compound::Contains, _)))
            });
            if !all_contains {
                return Err(value_error(
                    "If given condition is passed with `Contains`, then please pass the evaluated condition with its corresponding information in terms of intervals of each time stamp to be passed in given condition.",
                ));
            }
            let (intervals, swaps) = self.get_timerv_swaps(&condition, g)?;
            if self.disjoint_intervals(&intervals)? {
                match condition.node() {
                    Node::Compound(Compound::And, a) => {
                        let ps = a
                            .iter()
                            .map(|x| self.counting_probability(x, Some(g), true))
                            .collect::<Result<Vec<_>>>()?;
                        return self.mul(ps);
                    }
                    Node::Compound(Compound::Or, a) => {
                        let ps = a
                            .iter()
                            .map(|x| self.counting_probability(x, Some(g), true))
                            .collect::<Result<Vec<_>>>()?;
                        return self.add(ps);
                    }
                    _ => {}
                }
                condition = self.apply_swaps(&condition, &swaps)?;
            } else {
                return self.probability_node(&condition, Some(g));
            }
        }
        if check_numeric {
            return self.solve_numerical(&condition, None);
        }
        self.subst_probability(&condition, None, evaluate)
    }
    fn stochastic_query(
        &self,
        e: &Expr,
        given: Option<&Expr>,
        probability: bool,
        hints: StatsHints,
    ) -> Result<Expr> {
        let ps = self.stats_pspace(e)?;
        if class_of(&ps) != Some(C::StochasticPSpace) {
            return Err(Error::NotImplemented(String::new()));
        }
        let p = &ps.args()[1];
        if probability {
            self.process_probability(p, e, given, hints.evaluate)
        } else {
            self.process_expectation(p, e, given, true)
        }
    }
    #[allow(dead_code)]
    fn symbol_facts(&self, s: &Expr) -> Vec<(Fact, bool)> {
        match s.node() {
            Node::Symbol(sym) => sym.given().to_vec(),
            _ => vec![],
        }
    }
}

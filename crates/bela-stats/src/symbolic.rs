//! The symbolic probability expressions of
//! `sympy/stats/symbolic_probability.py`: `Probability`, `Expectation`,
//! `Variance`, `Covariance`, `Moment` and `CentralMoment`, with their
//! evaluation, expansion and rewriting.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{StatsClass, class_of, is_random, is_random_symbol, random_symbols, rv_pspace};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::traverse::post_order;

use StatsClass as C;

/// The hints of `Probability.doit` and `Expectation.doit` that bela
/// honours.
#[derive(Clone, Copy, Debug)]
pub struct StatsHints {
    pub deep: bool,
    pub evaluate: bool,
}

impl Default for StatsHints {
    fn default() -> Self {
        StatsHints {
            deep: true,
            evaluate: true,
        }
    }
}

fn condition_of(e: &Expr, n: usize) -> Option<&Expr> {
    e.args().get(n)
}

fn is_relational_or_boolean(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(k, _) => k.is_boolean(),
        Node::Special(s) => s.is_boolean(),
        Node::Symbol(_) => false,
        _ => false,
    }
}

fn has_class(e: &Expr, c: StatsClass) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| class_of(n) == Some(c))
}

fn sorted2(a: &Expr, b: &Expr) -> (Expr, Expr) {
    if crate::order::sort_key(b) < crate::order::sort_key(a) {
        (b.clone(), a.clone())
    } else {
        (a.clone(), b.clone())
    }
}

#[allow(dead_code)]
fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

#[allow(dead_code)]
fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SymbolicContext {
    /// `Probability(...).doit(**hints)`.
    fn probability_doit(&self, p: &Expr, hints: StatsHints) -> Result<Expr>;
    /// `Expectation(...).doit(**hints)`.
    fn expectation_doit(&self, e: &Expr, hints: StatsHints) -> Result<Expr>;
    /// `e.doit(**hints)` evaluating the probability expressions in `e`.
    fn stats_doit_deep(&self, e: &Expr, _hints: StatsHints) -> Result<Expr>;
    /// `Expectation.expand()`, `Variance.expand()` and
    /// `Covariance.expand()`; other nodes are returned unchanged.
    fn stats_expand(&self, e: &Expr) -> Result<Expr>;
    /// `e.rewrite(target)` of a symbolic probability node:
    /// `_eval_rewrite_as_<target>`, or None.
    fn stats_rewrite(&self, e: &Expr, target: &str) -> Result<Option<Expr>>;
}

impl SymbolicContext for crate::Context {
    fn probability_doit(&self, p: &Expr, hints: StatsHints) -> Result<Expr> {
        let condition = &p.args()[0];
        let given = condition_of(p, 1);
        if let Node::Compound(Compound::Not, a) = condition.node() {
            let inner = self.probability_node(&a[0], given)?;
            let v = self.probability_doit(&inner, hints)?;
            return self.sub(&self.one(), &v);
        }
        if has_class(condition, C::RandomIndexedSymbol) {
            return self.stochastic_query(condition, given, true, hints);
        }
        if let Some(g) = given.filter(|g| is_random_symbol(g)) {
            let condrv = random_symbols(condition);
            if condrv.len() == 1 && condrv[0] == *g {
                let inner = self.probability_node(condition, None)?;
                let v = self.probability_doit(&inner, hints)?;
                return self.stats_new(C::BernoulliDistribution, vec![v, self.zero(), self.one()]);
            }
            for rv in &condrv {
                if self.stats_dependent(rv, g)? {
                    return self.probability_node(condition, Some(g));
                }
            }
            let inner = self.probability_node(condition, None)?;
            return self.probability_doit(&inner, StatsHints::default());
        }
        if let Some(g) = given {
            if !is_relational_or_boolean(g) {
                return Err(Error::InvalidArgument(format!(
                    "{} is not a relational or combination of relationals",
                    crate::display::to_str(g)
                )));
            }
        }
        if given.is_some_and(|g| *g == self.boolean(false)) || *condition == self.boolean(false) {
            return Ok(self.zero());
        }
        if !is_relational_or_boolean(condition) {
            return Err(Error::InvalidArgument(format!(
                "{} is not a relational or combination of relationals",
                crate::display::to_str(condition)
            )));
        }
        if *condition == self.boolean(true) {
            return Ok(self.one());
        }
        if let Some(g) = given {
            let c = self.stats_given(condition, Some(g))?;
            let inner = self.probability_node(&c, None)?;
            return self.probability_doit(&inner, StatsHints::default());
        }
        let ps = self.stats_pspace(condition)?;
        if ps == self.empty_pspace() {
            return self.probability_node(condition, given);
        }
        let result = self.pspace_probability(&ps, condition)?;
        if hints.evaluate {
            return self.doit(&result);
        }
        Ok(result)
    }
    fn expectation_doit(&self, e: &Expr, hints: StatsHints) -> Result<Expr> {
        let condition = condition_of(e, 1).cloned();
        let mut expr = e.args()[0].clone();
        if hints.deep {
            expr = self.stats_doit_deep(&expr, hints)?;
        }
        if !is_random(&expr)
            || matches!(class_of(&expr), Some(C::Expectation | C::ExpectationMatrix))
        {
            return Ok(expr);
        }
        if has_class(&expr, C::RandomIndexedSymbol) {
            return self.stochastic_query(&expr, condition.as_ref(), false, hints);
        }
        if let Some(c) = &condition {
            let g = self.stats_given(&expr, Some(c))?;
            // `Expectation(given(expr, condition)).doit(**hints)`: the
            // constructor returns a non-random `given` result unchanged.
            let inner = self.expectation_node(&g, None)?;
            if !matches!(
                class_of(&inner),
                Some(C::Expectation | C::ExpectationMatrix)
            ) {
                return self.stats_doit_deep(&inner, hints);
            }
            return self.expectation_doit(&inner, hints);
        }
        if let Node::Add(_) = expr.node() {
            let mut terms = vec![];
            for arg in crate::order::sympy_args(&expr) {
                let t = self.expectation_node(&arg, None)?;
                if class_of(&arg) == Some(C::Expectation) {
                    terms.push(t);
                } else if class_of(&t) == Some(C::Expectation) {
                    terms.push(self.expectation_doit(&t, hints)?);
                } else {
                    terms.push(self.stats_doit_hinted(&t, hints)?);
                }
            }
            return self.add(terms);
        }
        if let Node::Mul(_) = expr.node() {
            if has_class(&expr, C::Expectation) {
                return Ok(expr);
            }
        }
        let ps = self.stats_pspace(&expr)?;
        if ps == self.empty_pspace() {
            return self.expectation_node(&expr, None);
        }
        let result = self.pspace_compute_expectation(&ps, &expr, None, hints.evaluate)?;
        if hints.evaluate {
            return self.stats_doit_deep(&result, hints);
        }
        Ok(result)
    }
    fn stats_doit_deep(&self, e: &Expr, _hints: StatsHints) -> Result<Expr> {
        self.doit(e)
    }
    fn stats_expand(&self, e: &Expr) -> Result<Expr> {
        match class_of(e) {
            Some(C::ExpectationMatrix | C::VarianceMatrix | C::CrossCovarianceMatrix) => {
                self.stats_matrix_expand(e)
            }
            Some(C::Expectation) => self.expectation_expand(e),
            Some(C::Variance) => self.variance_expand(e),
            Some(C::Covariance) => self.covariance_expand(e),
            _ => Ok(e.clone()),
        }
    }
    fn stats_rewrite(&self, e: &Expr, target: &str) -> Result<Option<Expr>> {
        let a = e.args();
        let Some(c) = class_of(e) else {
            return Ok(None);
        };
        Ok(Some(match (c, target) {
            (C::Probability, "Integral" | "Sum") => {
                let p = self.probability_node(&a[0], a.get(1))?;
                self.probability_doit(
                    &p,
                    StatsHints {
                        deep: true,
                        evaluate: false,
                    },
                )?
            }
            (C::Expectation, "Integral" | "Sum") => {
                let x = self.expectation_node(&a[0], a.get(1))?;
                if class_of(&x) != Some(C::Expectation) {
                    return Ok(Some(x));
                }
                self.expectation_doit(
                    &x,
                    StatsHints {
                        deep: false,
                        evaluate: false,
                    },
                )?
            }
            (C::Expectation, "Probability") => self.expectation_as_probability(&a[0], a.get(1))?,
            (C::Variance, "Expectation") => {
                let e1 = self.expectation_node(&self.pow(&a[0], &self.int(2))?, a.get(1))?;
                let e2 = self.pow(&self.expectation_node(&a[0], a.get(1))?, &self.int(2))?;
                self.sub(&e1, &e2)?
            }
            (C::Variance | C::Covariance | C::Moment | C::CentralMoment, "Probability") => {
                let x = self
                    .stats_rewrite(e, "Expectation")?
                    .unwrap_or_else(|| e.clone());
                self.rewrite_all(&x, "Probability")?
            }
            (C::Variance, "Integral" | "Sum") => self.stats_variance(&a[0], a.get(1), false)?,
            (C::Covariance, "Expectation") => {
                let e1 =
                    self.expectation_node(&self.mul([a[0].clone(), a[1].clone()])?, a.get(2))?;
                let e2 = self.mul([
                    self.expectation_node(&a[0], a.get(2))?,
                    self.expectation_node(&a[1], a.get(2))?,
                ])?;
                self.sub(&e1, &e2)?
            }
            (C::Covariance, "Integral" | "Sum") => {
                self.stats_covariance(&a[0], &a[1], a.get(2), false)?
            }
            (C::Moment, "Expectation") => {
                let d = self.sub(&a[0], &a[2])?;
                self.expectation_node(&self.pow(&d, &a[1])?, a.get(3))?
            }
            (C::Moment | C::CentralMoment, "Integral") => {
                let x = self
                    .stats_rewrite(e, "Expectation")?
                    .unwrap_or_else(|| e.clone());
                self.rewrite_all(&x, "Integral")?
            }
            (C::CentralMoment, "Expectation") => {
                let mu = self.expectation_node(&a[0], a.get(2))?;
                let mut margs = vec![a[0].clone(), a[1].clone(), mu];
                margs.extend(a.get(2).cloned());
                let m = self.stats_new(C::Moment, margs)?;
                self.stats_rewrite(&m, "Expectation")?.unwrap_or(m)
            }
            _ => return Ok(None),
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SymbolicContextInternal {
    /// `Probability(condition, given)`.
    fn probability_node(&self, cond: &Expr, given: Option<&Expr>) -> Result<Expr>;
    /// `Expectation(expr, condition)`.
    fn expectation_node(&self, e: &Expr, given: Option<&Expr>) -> Result<Expr>;
    /// `e.doit(**hints)` of a term: with `deep=False`, `Basic.doit`
    /// returns the term itself; only a class with its own `doit` (an
    /// unevaluated `Integral`, `Sum`, ...) still evaluates.
    fn stats_doit_hinted(&self, e: &Expr, hints: StatsHints) -> Result<Expr>;
    /// The `doit` of a stats node whose arguments are done (the core's
    /// `doit`): `Probability`, `Expectation`, `Moment` and `CentralMoment`
    /// evaluate; the other classes rebuild.
    fn stats_node_doit(&self, c: StatsClass, n: &Expr, args: Vec<Expr>) -> Result<Expr>;
    fn expectation_expand(&self, e: &Expr) -> Result<Expr>;
    fn variance_expand(&self, e: &Expr) -> Result<Expr>;
    /// `Variance(arg, condition)`.
    fn variance_node(&self, arg: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    /// `Covariance(a, b, condition)`.
    fn covariance_node(&self, a: &Expr, b: &Expr, condition: Option<&Expr>) -> Result<Expr>;
    fn covariance_expand(&self, e: &Expr) -> Result<Expr>;
    /// `Covariance._expand_single_argument(expr)`: (coefficient, random
    /// part) pairs.
    fn expand_single_argument(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>>;
    fn mul_nonrv_rv(&self, m: &Expr) -> Result<(Expr, Expr)>;
    /// `e.rewrite(target)` over the whole tree, for the probability nodes
    /// only.
    fn rewrite_all(&self, e: &Expr, target: &str) -> Result<Expr>;
    /// `Expectation._eval_rewrite_as_Probability(arg, condition)`.
    fn expectation_as_probability(&self, arg: &Expr, condition: Option<&Expr>) -> Result<Expr>;
}

impl SymbolicContextInternal for crate::Context {
    fn probability_node(&self, cond: &Expr, given: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![cond.clone()];
        args.extend(given.cloned());
        self.stats_new(C::Probability, args)
    }
    fn expectation_node(&self, e: &Expr, given: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![e.clone()];
        args.extend(given.cloned());
        self.stats_new(C::Expectation, args)
    }
    fn stats_doit_hinted(&self, e: &Expr, hints: StatsHints) -> Result<Expr> {
        let own_doit = matches!(
            e.node(),
            Node::Compound(
                Compound::Integral
                    | Compound::Sum
                    | Compound::Product
                    | Compound::Derivative
                    | Compound::Limit
                    | Compound::Subs,
                _
            )
        ) || class_of(e).is_some();
        if hints.deep || own_doit {
            return self.stats_doit_deep(e, hints);
        }
        Ok(e.clone())
    }
    fn stats_node_doit(&self, c: StatsClass, n: &Expr, args: Vec<Expr>) -> Result<Expr> {
        match c {
            C::Probability => self.probability_doit(n, StatsHints::default()),
            C::Expectation | C::ExpectationMatrix => {
                self.expectation_doit(n, StatsHints::default())
            }
            C::Moment | C::CentralMoment => {
                let e = self
                    .stats_rewrite(n, "Expectation")?
                    .unwrap_or_else(|| n.clone());
                self.doit(&e)
            }
            _ => self.stats_new(c, args),
        }
    }
    fn expectation_expand(&self, e: &Expr) -> Result<Expr> {
        let expr = &e.args()[0];
        let condition = condition_of(e, 1);
        if !is_random(expr) {
            return Ok(expr.clone());
        }
        let expand_terms = |terms: Vec<Expr>| -> Result<Expr> {
            let mut out = vec![];
            for a in terms {
                let ex = self.expectation_node(&a, condition)?;
                out.push(self.stats_expand(&ex)?);
            }
            self.add(out)
        };
        if let Node::Add(_) = expr.node() {
            return expand_terms(crate::order::sympy_args(expr));
        }
        let expanded = self.expand(expr)?;
        if let Node::Add(_) = expanded.node() {
            return expand_terms(crate::order::sympy_args(&expanded));
        }
        if let Node::Mul(_) = expr.node() {
            let (mut rv, mut nonrv) = (vec![], vec![]);
            for a in crate::order::sympy_args(expr) {
                if is_random(&a) {
                    rv.push(a);
                } else {
                    nonrv.push(a);
                }
            }
            let inner = self.expectation_node(&self.mul(rv)?, condition)?;
            return self.mul([self.mul(nonrv)?, inner]);
        }
        Ok(e.clone())
    }
    fn variance_expand(&self, e: &Expr) -> Result<Expr> {
        let arg = &e.args()[0];
        let condition = condition_of(e, 1);
        if !is_random(arg) {
            return Ok(self.zero());
        }
        if is_random_symbol(arg) {
            return Ok(e.clone());
        }
        match arg.node() {
            Node::Add(_) => {
                let rv: Vec<Expr> = crate::order::sympy_args(arg)
                    .into_iter()
                    .filter(is_random)
                    .collect();
                let mut variances = vec![];
                for x in &rv {
                    variances.push(self.variance_expand(&self.variance_node(x, condition)?)?);
                }
                let mut covs = vec![];
                for i in 0..rv.len() {
                    for j in i + 1..rv.len() {
                        let cv = self.covariance_node(&rv[i], &rv[j], condition)?;
                        covs.push(self.mul([self.int(2), self.stats_expand(&cv)?])?);
                    }
                }
                let v = self.add(variances)?;
                let c = self.add(covs)?;
                self.add([v, c])
            }
            Node::Mul(_) => {
                let (mut rv, mut nonrv) = (vec![], vec![]);
                for a in crate::order::sympy_args(arg) {
                    if is_random(&a) {
                        rv.push(a);
                    } else {
                        nonrv.push(self.pow(&a, &self.int(2))?);
                    }
                }
                if rv.is_empty() {
                    return Ok(self.zero());
                }
                let inner = self.variance_node(&self.mul(rv)?, condition)?;
                self.mul([self.mul(nonrv)?, inner])
            }
            _ => Ok(e.clone()),
        }
    }
    fn variance_node(&self, arg: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![arg.clone()];
        args.extend(condition.cloned());
        self.stats_new(C::Variance, args)
    }
    fn covariance_node(&self, a: &Expr, b: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![a.clone(), b.clone()];
        args.extend(condition.cloned());
        self.stats_new(C::Covariance, args)
    }
    fn covariance_expand(&self, e: &Expr) -> Result<Expr> {
        let (a1, a2) = (&e.args()[0], &e.args()[1]);
        let condition = condition_of(e, 2);
        if a1 == a2 {
            return self.variance_expand(&self.variance_node(a1, condition)?);
        }
        if !is_random(a1) || !is_random(a2) {
            return Ok(self.zero());
        }
        let (a1, a2) = sorted2(a1, a2);
        if is_random_symbol(&a1) && is_random_symbol(&a2) {
            return self.covariance_node(&a1, &a2, condition);
        }
        let l1 = self.expand_single_argument(&self.expand(&a1)?)?;
        let l2 = self.expand_single_argument(&self.expand(&a2)?)?;
        let mut addends = vec![];
        for (a, r1) in &l1 {
            for (b, r2) in &l2 {
                let (x, y) = sorted2(r1, r2);
                let cv = self.covariance_node(&x, &y, condition)?;
                addends.push(self.mul([a.clone(), b.clone(), cv])?);
            }
        }
        self.add(addends)
    }
    fn expand_single_argument(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>> {
        if is_random_symbol(e) {
            return Ok(vec![(self.one(), e.clone())]);
        }
        match e.node() {
            Node::Add(_) => {
                let mut out = vec![];
                for a in crate::order::sympy_args(e) {
                    if let Node::Mul(_) = a.node() {
                        out.push(self.mul_nonrv_rv(&a)?);
                    } else if is_random(&a) {
                        out.push((self.one(), a));
                    }
                }
                Ok(out)
            }
            Node::Mul(_) => Ok(vec![self.mul_nonrv_rv(e)?]),
            _ if is_random(e) => Ok(vec![(self.one(), e.clone())]),
            _ => Err(Error::Type("'NoneType' object is not iterable".into())),
        }
    }
    fn mul_nonrv_rv(&self, m: &Expr) -> Result<(Expr, Expr)> {
        let (mut rv, mut nonrv) = (vec![], vec![]);
        for a in crate::order::sympy_args(m) {
            if is_random(&a) {
                rv.push(a);
            } else {
                nonrv.push(a);
            }
        }
        Ok((self.mul(nonrv)?, self.mul(rv)?))
    }
    fn rewrite_all(&self, e: &Expr, target: &str) -> Result<Expr> {
        let mut map: Vec<(Expr, Expr)> = vec![];
        let mut memo: crate::hash::ExprMap<Expr> = Default::default();
        for n in post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = n.args().iter().map(|a| memo[a].clone()).collect();
            let rebuilt = if args.iter().zip(n.args()).all(|(x, y)| x == y) {
                n.clone()
            } else {
                self.rebuild(n.node(), args)?
            };
            let r = if class_of(&rebuilt).is_some() {
                self.stats_rewrite(&rebuilt, target)?.unwrap_or(rebuilt)
            } else {
                rebuilt
            };
            memo.insert(n, r);
        }
        let _ = &mut map;
        Ok(memo.remove(e).expect("root visited"))
    }
    fn expectation_as_probability(&self, arg: &Expr, condition: Option<&Expr>) -> Result<Expr> {
        let mut rvs: Vec<Expr> = post_order(std::slice::from_ref(arg))
            .into_iter()
            .filter(is_random_symbol)
            .collect();
        rvs.dedup();
        if rvs.len() > 1 {
            return Err(Error::NotImplemented(String::new()));
        }
        let Some(rv) = rvs.pop() else {
            return Ok(arg.clone());
        };
        let ps = rv_pspace(&rv);
        let name = match super::rv_symbol(&rv).node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => crate::display::to_str(super::rv_symbol(&rv)),
        };
        let symbol = if name.chars().next().is_some_and(char::is_uppercase) {
            self.symbol(&name.to_lowercase())
        } else {
            self.symbol(&format!("{name}_1"))
        };
        let replaced = self.xreplace_map(arg, &[(rv.clone(), symbol.clone())])?;
        let eq = self.relational(Compound::Equality, &rv, &symbol)?;
        let prob = self.probability_node(&eq, condition)?;
        let f = self.mul([replaced, prob])?;
        let set = self.domain_set(&self.pspace_domain(ps)?)?;
        if self.pspace_is_continuous(ps) == Some(true) {
            let lim = self.tuple_(vec![symbol, self.set_inf(&set)?, self.set_sup(&set)?]);
            return self.limits_new(Compound::Integral, &f, &[lim], 1);
        }
        if self.pspace_is_finite(ps) == Some(true) {
            return Err(Error::NotImplemented(String::new()));
        }
        let sup = self.set_sup(&self.pspace_set(ps)?)?;
        let lim = self.tuple_(vec![symbol, self.set_inf(&set)?, sup]);
        self.limits_new(Compound::Sum, &f, &[lim], 1)
    }
}

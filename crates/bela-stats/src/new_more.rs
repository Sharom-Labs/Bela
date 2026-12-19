//! The constructors of the joint, matrix, random matrix and stochastic
//! process classes (`joint_rv.py`, `matrix_distributions.py`,
//! `random_matrix*.py`, `stochastic_process*.py`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::{StatsClass, class_of, random_symbols, value_error};
use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use bela_matrices::expressions as mx;

use StatsClass as C;

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

fn symbol_check(e: &Expr) -> Result<()> {
    if is_symbol(e) {
        Ok(())
    } else {
        Err(Error::Type(format!(
            "{} is neither a Symbol nor a string",
            crate::display::to_str(e)
        )))
    }
}

/// `_value_check(condition, message)` of a single condition.
fn value_check(c: &Context, cond: &Expr, msg: &str) -> Result<()> {
    if *cond == c.boolean(false) {
        return Err(value_error(msg));
    }
    Ok(())
}

/// Python's `bool()` of a condition (a relational is undecidable).
fn py_truth(c: &Context, e: &Expr) -> Result<bool> {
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

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NewMoreContext {
    /// `DiscreteMarkovChain(sym, state_space, trans_probs)` (the generator
    /// matrix for `ContinuousMarkovChain`): `MarkovProcess._sanity_checks`.
    /// A missing argument is `None` (the bindings convert the state space).
    fn markov_chain_new_opt(
        &self,
        c: StatsClass,
        sym: &Expr,
        state_space: Option<&Expr>,
        trans: Option<&Expr>,
    ) -> Result<Expr>;
}

impl NewMoreContext for crate::Context {
    fn markov_chain_new_opt(
        &self,
        c: StatsClass,
        sym: &Expr,
        state_space: Option<&Expr>,
        trans: Option<&Expr>,
    ) -> Result<Expr> {
        symbol_check(sym)?;
        let range = |n: &Expr| self.stats_range(std::slice::from_ref(n));
        let tname = self.str_atom("_T");
        let (ss, tp) = match (state_space, trans) {
            (None, None) => {
                let n = self.dummy(
                    Some("n"),
                    &[(Fact::Integer, true), (Fact::Nonnegative, true)],
                    None,
                )?;
                let ss = self.state_range(&range(&n)?)?;
                let tp = mx::matexpr::symbol(self, &tname, &n, &n)?;
                (ss, self.matrix_checks(&tp)?)
            }
            (None, Some(t)) => {
                let t = self.matrix_checks(t)?;
                let (rows, _) = mx::shape::shape(&t)?;
                (self.state_range(&range(&rows)?)?, t)
            }
            (Some(s), None) => {
                let s = self.state_converted(s)?;
                let n = self.state_space_size(&s)?;
                (s, mx::matexpr::symbol(self, &tname, &n, &n)?)
            }
            (Some(s), Some(t)) => {
                let s = self.state_converted(s)?;
                let t = self.matrix_checks(t)?;
                let (rows, _) = mx::shape::shape(&t)?;
                if self.state_space_size(&s)? != rows {
                    return Err(value_error(
                        "The size of the state space and the number of rows of the transition matrix must be the same.",
                    ));
                }
                (s, t)
            }
        };
        Ok(self.stats_raw(c, vec![sym.clone(), ss, tp]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NewMoreContextInternal {
    /// The constructors of the classes of this module; `None` for the
    /// others.
    fn stats_new_more(&self, c: StatsClass, args: &[Expr]) -> Option<Result<Expr>>;
    /// `JointPSpace(sym, dist)`: a single space for a single distribution.
    fn joint_pspace_new(&self, args: &[Expr]) -> Result<Expr>;
    /// `MarginalDistribution(dist, *rvs)`.
    fn marginal_distribution_new(&self, args: &[Expr]) -> Result<Expr>;
    /// `StochasticPSpace(sym, process, distribution=Distribution())`.
    fn stochastic_pspace_new(&self, args: &[Expr]) -> Result<Expr>;
    /// `StochasticProcess(sym, state_space=S.Reals)`.
    fn stochastic_process_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr>;
    /// The size of a state space: a Range's or a Tuple's.
    fn state_space_size(&self, ss: &Expr) -> Result<Expr>;
    /// `_state_converter` of a Range: its elements as a Tuple when it is
    /// finite and explicit, else the Range.
    fn state_range(&self, r: &Expr) -> Result<Expr>;
    /// `_matrix_checks(matrix)`.
    fn matrix_checks(&self, m: &Expr) -> Result<Expr>;
    /// A state space given as a Tuple or a Range (converted by the
    /// bindings from Python's lists and sets).
    fn state_converted(&self, s: &Expr) -> Result<Expr>;
    fn markov_chain_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr>;
    /// `BernoulliProcess(sym, p, success=1, failure=0)`.
    fn bernoulli_process_new(&self, args: &[Expr]) -> Result<Expr>;
    /// `PoissonProcess(sym, lamda)` and `GammaProcess(sym, lamda, gamma)`.
    fn positive_process_new(&self, c: StatsClass, args: &[Expr], msgs: &[&str]) -> Result<Expr>;
    /// `TransitionMatrixOf(process, matrix)` and `GeneratorMatrixOf`.
    fn matrix_of_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr>;
    /// `StochasticStateSpaceOf(process, state_space)`.
    fn state_space_of_new(&self, args: &[Expr]) -> Result<Expr>;
}

impl NewMoreContextInternal for crate::Context {
    fn stats_new_more(&self, c: StatsClass, args: &[Expr]) -> Option<Result<Expr>> {
        Some(match c {
            C::JointPSpace => self.joint_pspace_new(args),
            C::MarginalDistribution => self.marginal_distribution_new(args),
            C::StochasticPSpace => self.stochastic_pspace_new(args),
            C::StochasticProcess
            | C::DiscreteTimeStochasticProcess
            | C::ContinuousTimeStochasticProcess
            | C::MarkovProcess
            | C::CountingProcess => self.stochastic_process_new(c, args),
            C::DiscreteMarkovChain | C::ContinuousMarkovChain => self.markov_chain_new(c, args),
            C::BernoulliProcess => self.bernoulli_process_new(args),
            C::PoissonProcess => {
                self.positive_process_new(c, args, &["lamda should be a positive number."])
            }
            C::GammaProcess => self.positive_process_new(
                c,
                args,
                &[
                    "lamda should be a positive number",
                    "gamma should be a positive number",
                ],
            ),
            C::WienerProcess => args
                .first()
                .ok_or_else(|| Error::Type("missing sym".into()))
                .and_then(|s| {
                    symbol_check(s)?;
                    Ok(self.stats_raw(c, vec![s.clone()]))
                }),
            C::TransitionMatrixOf | C::GeneratorMatrixOf => self.matrix_of_new(c, args),
            C::StochasticStateSpaceOf => self.state_space_of_new(args),
            C::RandomMatrixPSpace => (|| {
                symbol_check(&args[0])?;
                Ok(self.stats_raw(c, args.to_vec()))
            })(),
            c if c.is_ensemble() => (|| {
                symbol_check(&args[0])?;
                let dim = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| self.special(Special::NaN));
                if ask(&dim, Fact::Integer) == Some(false) {
                    return Err(value_error(format!(
                        "Dimension of the random matrices must be integers, received {} instead.",
                        crate::display::to_str(&dim)
                    )));
                }
                Ok(self.stats_raw(c, vec![args[0].clone(), dim]))
            })(),
            C::MatrixPSpace => (|| {
                symbol_check(&args[0])?;
                let ints = args[2..]
                    .iter()
                    .all(|d| ask(d, Fact::Integer) == Some(true));
                if !ints {
                    return Err(value_error("Dimensions should be integers"));
                }
                Ok(self.stats_raw(c, args.to_vec()))
            })(),
            C::ExpectationMatrix | C::VarianceMatrix | C::CrossCovarianceMatrix => {
                if c == C::ExpectationMatrix && args.len() == 1 && !super::is_random(&args[0]) {
                    Ok(args[0].clone())
                } else {
                    let e = self.stats_raw(c, args.to_vec());
                    self.stats_matrix_shape(&e).map(|_| e)
                }
            }
            _ => return None,
        })
    }
    fn joint_pspace_new(&self, args: &[Expr]) -> Result<Expr> {
        let (sym, dist) = (&args[0], &args[1]);
        match class_of(dist) {
            Some(d) if d.is_single_continuous() => {
                self.stats_new(C::SingleContinuousPSpace, vec![sym.clone(), dist.clone()])
            }
            Some(d) if d.is_single_discrete() => {
                self.stats_new(C::SingleDiscretePSpace, vec![sym.clone(), dist.clone()])
            }
            _ => {
                symbol_check(sym)?;
                Ok(self.stats_raw(C::JointPSpace, vec![sym.clone(), dist.clone()]))
            }
        }
    }
    fn marginal_distribution_new(&self, args: &[Expr]) -> Result<Expr> {
        let dist = &args[0];
        let mut rvs: Vec<Expr> = args[1..].to_vec();
        if rvs.len() == 1 && matches!(rvs[0].node(), Node::Compound(Compound::Tuple, _)) {
            rvs = rvs[0].args().to_vec();
        }
        let ok = rvs.iter().all(|r| {
            super::is_random_symbol(r)
                || crate::indexed::kind(r).is_some_and(|k| k == crate::indexed::Kind::Indexed)
        });
        if !ok {
            return Err(value_error(
                "Marginal distribution can be intitialised only in terms of random variables or indexed random variables",
            ));
        }
        let joint = class_of(dist).is_some_and(StatsClass::is_joint_distribution);
        if !joint && random_symbols(dist).is_empty() {
            return Ok(dist.clone());
        }
        Ok(self.stats_raw(
            C::MarginalDistribution,
            vec![dist.clone(), self.tuple_(rvs)],
        ))
    }
    fn stochastic_pspace_new(&self, args: &[Expr]) -> Result<Expr> {
        symbol_check(&args[0])?;
        if !args
            .get(1)
            .and_then(class_of)
            .is_some_and(StatsClass::is_process)
        {
            return Err(Error::Type(
                "`process` must be an instance of StochasticProcess.".into(),
            ));
        }
        let dist = match args.get(2) {
            Some(d) => d.clone(),
            None => self.stats_raw(C::Distribution, vec![]),
        };
        Ok(self.stats_raw(
            C::StochasticPSpace,
            vec![args[0].clone(), args[1].clone(), dist],
        ))
    }
    fn stochastic_process_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr> {
        symbol_check(&args[0])?;
        let ss = match args.get(1) {
            Some(s) => s.clone(),
            None => self.set_singleton(Compound::Reals),
        };
        if !crate::set_node::is_set(&ss) {
            return Err(Error::Type(format!(
                "{} is not an instance of list/tuple/set.",
                crate::display::to_str(&ss)
            )));
        }
        Ok(self.stats_raw(c, vec![args[0].clone(), ss]))
    }
    fn state_space_size(&self, ss: &Expr) -> Result<Expr> {
        match ss.node() {
            Node::Compound(Compound::Range, a) => {
                let q = self.div(&self.sub(&a[1], &a[0])?, &a[2])?;
                self.func(Func::Ceiling, &[q])
            }
            _ => Ok(self.int(ss.args().len() as i64)),
        }
    }
    fn state_range(&self, r: &Expr) -> Result<Expr> {
        match self.set_elements(r) {
            Ok(items) if self.range_size(r).is_ok_and(|n| n.as_number().is_some()) => {
                Ok(self.tuple_(items))
            }
            _ => Ok(r.clone()),
        }
    }
    fn matrix_checks(&self, m: &Expr) -> Result<Expr> {
        if !(mx::is(m, mx::MatClass::ImmutableDenseMatrix) || mx::is(m, mx::MatClass::MatrixSymbol))
        {
            return Err(Error::Type(
                "Transition probabilities either should be a Matrix or a MatrixSymbol.".into(),
            ));
        }
        let (r, c) = mx::shape::shape(m)?;
        if r != c {
            return Err(Error::NonSquare(format!(
                "{} is not a square matrix",
                crate::display::to_str(m)
            )));
        }
        Ok(m.clone())
    }
    fn state_converted(&self, s: &Expr) -> Result<Expr> {
        match s.node() {
            Node::Compound(Compound::Range, _) => self.state_range(s),
            Node::Compound(Compound::FiniteSet, a) => Ok(self.tuple_(a.to_vec())),
            _ => Ok(s.clone()),
        }
    }
    fn markov_chain_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr> {
        self.markov_chain_new_opt(c, &args[0], args.get(1), args.get(2))
    }
    fn bernoulli_process_new(&self, args: &[Expr]) -> Result<Expr> {
        let p = &args[1];
        let ge = self.relational(Compound::GreaterThan, p, &self.zero())?;
        // Python's `p >= 0 and p <= 1`
        let cond = if py_truth(self, &ge)? {
            self.relational(Compound::LessThan, p, &self.one())?
        } else {
            ge
        };
        if !matches!(cond.node(), Node::Special(Special::True | Special::False)) {
            py_truth(self, &cond)?;
        }
        value_check(self, &cond, "Value of p must be between 0 and 1.")?;
        symbol_check(&args[0])?;
        let success = args.get(2).cloned().unwrap_or_else(|| self.one());
        let failure = args.get(3).cloned().unwrap_or_else(|| self.zero());
        Ok(self.stats_raw(
            C::BernoulliProcess,
            vec![args[0].clone(), p.clone(), success, failure],
        ))
    }
    fn positive_process_new(&self, c: StatsClass, args: &[Expr], msgs: &[&str]) -> Result<Expr> {
        for (a, msg) in args[1..].iter().zip(msgs) {
            let cond = self.relational(Compound::StrictGreaterThan, a, &self.zero())?;
            value_check(self, &cond, msg)?;
        }
        symbol_check(&args[0])?;
        Ok(self.stats_raw(c, args.to_vec()))
    }
    fn matrix_of_new(&self, c: StatsClass, args: &[Expr]) -> Result<Expr> {
        let (want, msg) = if c == C::TransitionMatrixOf {
            (
                C::DiscreteMarkovChain,
                "Currently only DiscreteMarkovChain support TransitionMatrixOf.",
            )
        } else {
            (
                C::ContinuousMarkovChain,
                "Currently only ContinuousMarkovChain support GeneratorMatrixOf.",
            )
        };
        if class_of(&args[0]) != Some(want) {
            return Err(value_error(msg));
        }
        let m = self.matrix_checks(&args[1])?;
        Ok(self.stats_raw(c, vec![args[0].clone(), m]))
    }
    fn state_space_of_new(&self, args: &[Expr]) -> Result<Expr> {
        if !matches!(
            class_of(&args[0]),
            Some(C::DiscreteMarkovChain | C::ContinuousMarkovChain)
        ) {
            return Err(value_error(
                "Currently only DiscreteMarkovChain and ContinuousMarkovChain support StochasticStateSpaceOf.",
            ));
        }
        let s = self.state_converted(&args[1])?;
        let n = self.state_space_size(&s)?;
        let idx = self.stats_range(std::slice::from_ref(&n))?;
        Ok(self.stats_raw(C::StochasticStateSpaceOf, vec![args[0].clone(), idx]))
    }
}

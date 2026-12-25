//! Probability and statistics (`sympy.stats`): random symbols,
//! probability spaces, domains and distributions, and the queries on them
//! (`P`, `E`, `density`, `cdf`, `variance`, ...).
//!
//! Every object is a `Compound::Ext` family-92 node with SymPy's arguments, its
//! class a [`StatsClass`]. The methods SymPy defines on each class are
//! functions here dispatching on the class; the queries compute with the
//! integrals, sums, equation solving and simplification of the core, as
//! SymPy's do, so that results have SymPy's form.
//!
//! Ported from SymPy 1.14 (`sympy/stats`), Copyright (c) SymPy Development
//! Team, BSD-3-Clause.
//!
//! Stats class metadata staged for merge into its existing owner.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::RangeContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub use crate::metadata::classes;
mod compound;
mod crv;
mod crv_types;
mod dist;
mod domain;
mod drv;
mod drv_types;
mod error_prop;
mod formula;
mod frv;
mod frv_types;
mod install;
mod interface;
mod joint;
mod markov;
mod matrix_dist;
mod matrix_symbolic;
mod new;
mod new_more;
mod pspace;
mod query;
mod random_matrix;
mod sampling;
mod stochastic;
mod symbolic;
mod transformed;

pub use crate::metadata::{DomainForm, StatsClass, class_of, domain_form, is_random_symbol};
pub use dist::with_integrate_hints;
pub use frv::{DistDict, FiniteDensity};
pub use install::install;
pub use query::Density;
pub use sampling::{SampleConv, SampleKwarg, SampleLib, SamplePlan, SampleSize};
pub use symbolic::StatsHints;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;
use crate::traverse::post_order;

fn is_class(e: &Expr, f: impl Fn(StatsClass) -> bool) -> bool {
    class_of(e).is_some_and(f)
}

/// `is_random(x)`: whether a free symbol of `x` is a random symbol (a
/// random matrix model is random itself).
pub fn is_random(e: &Expr) -> bool {
    if is_class(e, |c| c.is_random_symbol() || c.is_ensemble()) {
        return true;
    }
    let c = e.context();
    c.free_symbols(e).iter().any(is_random_symbol)
}

/// `random_symbols(expr)`: the random symbols in `expr`, sorted by name.
pub fn random_symbols(e: &Expr) -> Vec<Expr> {
    let mut v: Vec<Expr> = post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(is_random_symbol)
        .collect();
    v.sort_by_key(symbol_name);
    v
}

/// The name of a random symbol (its symbol's name, or the `str` of an
/// indexed one's).
fn symbol_name(rv: &Expr) -> String {
    let s = &rv.args()[0];
    match s.node() {
        Node::Symbol(sym) => sym.name().to_string(),
        _ => crate::display::to_str(s),
    }
}

/// `rv.symbol`.
pub(crate) fn rv_symbol(rv: &Expr) -> &Expr {
    &rv.args()[0]
}

/// `rv.pspace`.
pub(crate) fn rv_pspace(rv: &Expr) -> &Expr {
    rv.args().last().expect("a random symbol has a pspace")
}

fn value_error(m: impl Into<String>) -> Error {
    Error::InvalidArgument(m.into())
}

fn not_implemented(m: impl Into<String>) -> Error {
    Error::NotImplemented(m.into())
}

/// The form `_print_RandomDomain` prints a domain in. Errors that SymPy's
/// printer would raise fall back to the next form.
fn domain_form_of(d: &Expr) -> DomainForm {
    let c = d.context();
    let symbols = || {
        c.domain_symbols(d)
            .and_then(|s| c.finite_set(s, true))
            .unwrap_or_else(|_| d.args()[0].clone())
    };
    if c.domain_has_as_boolean(d) {
        if let Ok(b) = c.domain_as_boolean(d) {
            return DomainForm::Boolean(b);
        }
    }
    if let Ok(set) = c.domain_set(d) {
        return DomainForm::Set(symbols(), set);
    }
    DomainForm::Symbols(symbols())
}

/// The parameter names of a distribution of the types, and the defaults
/// of the trailing ones.
pub fn spec_argnames(c: StatsClass) -> Option<(Vec<&'static str>, Vec<&'static str>)> {
    if let Some(a) = joint::joint_argnames(c) {
        return Some((a.to_vec(), vec![]));
    }
    crv_types::spec(c).map(|s| (s.args.to_vec(), s.defaults.to_vec()))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootContext {
    /// A stats node built without its constructor (`evaluate=False`).
    fn stats_raw_pub(&self, c: StatsClass, args: Vec<Expr>) -> Expr;
    /// `rv_subs(expr, symbols)`: `expr.subs` of the random symbols (all of
    /// them by default) by their symbols.
    fn rv_subs(&self, e: &Expr, rvs: Option<&[Expr]>) -> Result<Expr>;
    /// `pspace(expr)`: the probability space of a random expression.
    fn stats_pspace(&self, e: &Expr) -> Result<Expr>;
}

impl RootContext for crate::Context {
    fn stats_raw_pub(&self, c: StatsClass, args: Vec<Expr>) -> Expr {
        self.stats_raw(c, args)
    }
    fn rv_subs(&self, e: &Expr, rvs: Option<&[Expr]>) -> Result<Expr> {
        let all;
        let rvs = match rvs {
            Some(r) => r,
            None => {
                all = random_symbols(e);
                &all
            }
        };
        let pairs = rvs
            .iter()
            .map(|rv| (rv.clone(), rv_symbol(rv).clone()))
            .collect::<Vec<_>>();
        self.subs_dict(e, &pairs)
    }
    fn stats_pspace(&self, e: &Expr) -> Result<Expr> {
        if is_random_symbol(e) {
            return Ok(rv_pspace(e).clone());
        }
        let nodes = post_order(std::slice::from_ref(e));
        if let Some(rm) = nodes
            .iter()
            .find(|n| class_of(n) == Some(StatsClass::RandomMatrixSymbol))
        {
            return Ok(rv_pspace(rm).clone());
        }
        let rvs = random_symbols(e);
        if rvs.is_empty() {
            return Err(value_error(format!(
                "Expression containing Random Variable expected, not {}",
                crate::display::to_str(e)
            )));
        }
        let first = rv_pspace(&rvs[0]);
        if rvs.iter().all(|rv| rv_pspace(rv) == first) {
            return Ok(first.clone());
        }
        for rv in &rvs {
            if matches!(
                class_of(rv_pspace(rv)),
                Some(StatsClass::CompoundPSpace | StatsClass::StochasticPSpace)
            ) {
                return Ok(rv_pspace(rv).clone());
            }
        }
        let spaces = rvs.iter().map(|rv| rv_pspace(rv).clone()).collect();
        self.stats_new(StatsClass::IndependentProductPSpace, spaces)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    /// A stats node, unevaluated.
    fn stats_raw(&self, c: StatsClass, args: Vec<Expr>) -> Expr;
    /// `expr.xreplace({rv: rv.symbol for rv in rvs})`.
    fn rv_to_symbols(&self, e: &Expr, rvs: &[Expr]) -> Result<Expr>;
    /// `expr.xreplace(map)`.
    fn xreplace_map(&self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr>;
    /// `Range(*args)`: `Range(stop)`, `Range(start, stop)` or
    /// `Range(start, stop, step)`.
    fn stats_range(&self, args: &[Expr]) -> Result<Expr>;
    /// `PSpace()`: the empty probability space.
    fn empty_pspace(&self) -> Expr;
    /// A fresh `Dummy(name, **assumptions)`.
    fn stats_dummy(&self, name: &str, given: &[(crate::assume::Fact, bool)]) -> Expr;
}

impl RootContextInternal for crate::Context {
    fn stats_raw(&self, c: StatsClass, args: Vec<Expr>) -> Expr {
        install();
        self.intern(Node::Compound(c.head(), args.into()))
    }
    fn rv_to_symbols(&self, e: &Expr, rvs: &[Expr]) -> Result<Expr> {
        if rvs.is_empty() {
            return Ok(e.clone());
        }
        let map: ExprMap<Expr> = rvs
            .iter()
            .map(|rv| (rv.clone(), rv_symbol(rv).clone()))
            .collect();
        Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0))
    }
    fn xreplace_map(&self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr> {
        let map: ExprMap<Expr> = map.iter().cloned().collect();
        Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0))
    }
    fn stats_range(&self, args: &[Expr]) -> Result<Expr> {
        match args {
            [stop] => self.range_new(&[self.zero(), stop.clone(), self.one()]),
            [start, stop] => self.range_new(&[start.clone(), stop.clone(), self.one()]),
            _ => self.range_new(args),
        }
    }
    fn empty_pspace(&self) -> Expr {
        self.stats_raw(StatsClass::PSpace, vec![])
    }
    fn stats_dummy(&self, name: &str, given: &[(crate::assume::Fact, bool)]) -> Expr {
        self.dummy(Some(name), given, None)
            .expect("consistent dummy assumptions")
    }
}

// From the kernel's `stats_class` module.
pub mod metadata;
pub use metadata::*;

#[cfg(test)]
mod test_support;

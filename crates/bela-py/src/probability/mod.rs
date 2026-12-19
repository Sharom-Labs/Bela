//! Bindings for `bela_stats` (`sympy.stats`): the extension
//! module `sympy_bela._sympy_bela.stats`, which `python/sympy_bela/stats` binds to its
//! classes and functions.
use bela_stats::prelude::CompoundContext as _;
use bela_stats::prelude::DistContext as _;
use bela_stats::prelude::DomainContext as _;
use bela_stats::prelude::FrvContext as _;
use bela_stats::prelude::JointContext as _;
use bela_stats::prelude::MatrixSymbolicContext as _;
use bela_stats::prelude::NewContext as _;
use bela_stats::prelude::NewMoreContext as _;
use bela_stats::prelude::PspaceContext as _;
use bela_stats::prelude::RandomMatrixContext as _;
use bela_stats::prelude::RootContext as _;
use bela_stats::prelude::StochasticContext as _;
use bela_stats::prelude::SymbolicContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};

use crate::{Out, ctx, err, require, take_callback_error};
use bela_core::Expr;
use bela_stats::Density;
use bela_stats::DistDict;
use bela_stats::StatsClass;
use bela_stats::StatsHints;

mod markov;
mod markov_sampling;
use markov_sampling::markov_sample;
mod matrix_dist;
mod sampling;
mod sampling_iter;
mod sampling_queries;
use markov::markov_index_of;
use matrix_dist::{matrix_dist_dimension, matrix_dist_pdf};
use sampling::{dist_sample, do_sample, do_sample_pymc, multi_sample};
use sampling_iter::{sample, sample_iter, sampling_density, sampling_e, sampling_p};
use sampling_queries::sampled_query;

fn done<T>(r: bela_core::Result<T>) -> PyResult<T> {
    take_callback_error()?;
    r.map_err(err)
}

fn arg(e: &Bound<'_, PyAny>) -> PyResult<Expr> {
    crate::core::sympify::sympify_expr(e)
}

fn opt(e: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Expr>> {
    match e {
        Some(x) if !x.is_none() => arg(x).map(Some),
        _ => Ok(None),
    }
}

fn outs(v: Vec<Expr>) -> Vec<Out> {
    v.into_iter().map(Out).collect()
}

fn class(name: &str) -> PyResult<StatsClass> {
    StatsClass::from_name(name)
        .ok_or_else(|| PyTypeError::new_err(format!("{name} is not a stats class")))
}

fn exprs(seq: &Bound<'_, PyAny>) -> PyResult<Vec<Expr>> {
    seq.try_iter()?.map(|x| arg(&x?)).collect()
}

/// A density as SymPy returns it: an expression, or a `FiniteDensity`
/// (`dict_class` is the Python class to build, a plain `dict` for a cdf).
fn density_out<'py>(py: Python<'py>, d: Density, dict_class: &str) -> PyResult<Bound<'py, PyAny>> {
    match d {
        Density::Expr(e) => Out(e).into_pyobject(py),
        Density::Finite(items) => pairs_dict(py, items, dict_class),
    }
}

fn pairs_dict<'py>(
    py: Python<'py>,
    items: Vec<(Expr, Expr)>,
    dict_class: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let d = if dict_class == "dict" {
        PyDict::new(py).into_any()
    } else {
        py.import("sympy_bela.stats.frv")?
            .getattr(dict_class)?
            .call0()?
    };
    for (k, v) in items {
        d.set_item(Out(k), Out(v))?;
    }
    Ok(d)
}

// `cls(*args)` of a stats class.
#[doc = ""]
#[pyfunction]
#[pyo3(signature = (name, *args))]
fn new(name: &str, args: &Bound<'_, PyTuple>) -> PyResult<Out> {
    let c = class(name)?;
    let a = exprs(args.as_any())?;
    done(ctx().stats_new(c, a)).map(Out)
}

/// `DiscreteMarkovChain(sym, state_space, trans_probs)` and
/// `ContinuousMarkovChain(sym, state_space, gen_mat)`, the state space
/// converted by the bindings.
#[pyfunction]
#[pyo3(signature = (name, sym, state_space = None, matrix = None))]
fn markov_new(
    name: &str,
    sym: &Bound<'_, PyAny>,
    state_space: Option<&Bound<'_, PyAny>>,
    matrix: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let c = class(name)?;
    let s = arg(sym)?;
    let (ss, m) = (opt(state_space)?, opt(matrix)?);
    done(ctx().markov_chain_new_opt(c, &s, ss.as_ref(), m.as_ref())).map(Out)
}

/// `multivariate_rv(cls, sym, *args)` of the joint types.
#[pyfunction]
fn multivariate_rv(name: &Bound<'_, PyAny>, cls: &str, args: &Bound<'_, PyAny>) -> PyResult<Out> {
    let n = require(name)?;
    let a = exprs(args)?;
    done(ctx().stats_multivariate_rv(&n, class(cls)?, a)).map(Out)
}

/// `JointRandomSymbol[key]` (None outside a joint space).
#[pyfunction]
fn joint_getitem(rv: &Bound<'_, PyAny>, key: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let rv = require(rv)?;
    done(ctx().joint_getitem(&rv, &arg(key)?)).map(|r| r.map(Out))
}

/// `marginal_distribution(rv, *indices)`.
#[pyfunction]
fn joint_component_count(ps: &Bound<'_, PyAny>) -> PyResult<Out> {
    done(ctx().joint_component_count(&require(ps)?)).map(Out)
}

/// `dist(*args)`.
#[pyfunction]
#[pyo3(signature = (d, *args))]
fn dist_call(d: &Bound<'_, PyAny>, args: &Bound<'_, PyTuple>) -> PyResult<Out> {
    let d = require(d)?;
    let a = exprs(args.as_any())?;
    done(ctx().dist_call(&d, &a)).map(Out)
}

/// `process[time]` (`call=False`) or `process(time)` (`call=True`).
#[pyfunction]
fn process_at(p: &Bound<'_, PyAny>, time: &Bound<'_, PyAny>, call: bool) -> PyResult<Out> {
    let p = require(p)?;
    done(ctx().process_at(&p, &arg(time)?, call)).map(Out)
}

/// `process.probability(condition, given, evaluate)`.
#[pyfunction]
#[pyo3(signature = (p, condition, given = None, evaluate = true))]
fn process_probability(
    p: &Bound<'_, PyAny>,
    condition: &Bound<'_, PyAny>,
    given: Option<&Bound<'_, PyAny>>,
    evaluate: bool,
) -> PyResult<Out> {
    let p = require(p)?;
    let g = opt(given)?;
    done(ctx().process_probability(&p, &arg(condition)?, g.as_ref(), evaluate)).map(Out)
}

/// `process.expectation(expr, condition, evaluate)`.
#[pyfunction]
#[pyo3(signature = (p, expr, condition = None, evaluate = true))]
fn process_expectation(
    p: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    condition: Option<&Bound<'_, PyAny>>,
    evaluate: bool,
) -> PyResult<Out> {
    let p = require(p)?;
    let c = opt(condition)?;
    done(ctx().process_expectation(&p, &arg(expr)?, c.as_ref(), evaluate)).map(Out)
}

/// Matrix probability shapes; SymPy's row cross-covariance uses Python 1s.
#[pyfunction]
fn matrix_probability_shape<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let expr = require(e)?;
    let (rows, cols) = done(ctx().stats_matrix_shape(&expr))?;
    if bela_stats::class_of(&expr) == Some(StatsClass::CrossCovarianceMatrix)
        && !done(bela_matrices::expressions::shape(&expr.args()[0]))?
            .1
            .is_one()
    {
        return PyTuple::new(e.py(), [1, 1]);
    }
    PyTuple::new(e.py(), [Out(rows), Out(cols)])
}

#[pyfunction]
fn ensemble_density(model: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<Out> {
    done(ctx().ensemble_density(&require(model)?, &arg(expr)?)).map(Out)
}

#[pyfunction]
fn ensemble_normalization(model: &Bound<'_, PyAny>) -> PyResult<Out> {
    done(ctx().ensemble_normalization(&require(model)?)).map(Out)
}

/// `model.joint_eigen_distribution()` of a random matrix ensemble.
#[pyfunction]
fn ensemble_joint_eigen(model: &Bound<'_, PyAny>) -> PyResult<Out> {
    done(ctx().ensemble_joint_eigen(&require(model)?)).map(Out)
}

/// `model.level_spacing_distribution()` of a Gaussian ensemble.
#[pyfunction]
fn ensemble_level_spacing(model: &Bound<'_, PyAny>) -> PyResult<Out> {
    done(ctx().ensemble_level_spacing(&require(model)?)).map(Out)
}

/// `joint_eigen_distribution(mat)`.
/// `JointEigenDistribution(mat)` of an explicit matrix.
/// `rv.key` of a random indexed symbol.
#[pyfunction]
fn ris_key(rv: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    Ok(ctx().ris_key(&require(rv)?).map(Out))
}

/// A stats node built without its constructor (`evaluate=False`).
#[pyfunction]
#[pyo3(signature = (name, *args))]
fn raw(name: &str, args: &Bound<'_, PyTuple>) -> PyResult<Out> {
    let c = class(name)?;
    let a = exprs(args.as_any())?;
    Ok(Out(ctx().stats_raw_pub(c, a)))
}

/// `rv(name, cls, args, check)` of the crv, drv and frv types.
#[pyfunction]
#[pyo3(signature = (name, cls, args, check = true))]
fn rv(name: &Bound<'_, PyAny>, cls: &str, args: &Bound<'_, PyAny>, check: bool) -> PyResult<Out> {
    let n = require(name)?;
    let a = exprs(args)?;
    done(ctx().stats_rv(&n, class(cls)?, a, check)).map(Out)
}

/// The classes: `(name, module)` pairs.
#[pyfunction]
fn classes() -> Vec<(&'static str, &'static str)> {
    StatsClass::ALL
        .iter()
        .map(|c| (c.name(), c.module()))
        .collect()
}

/// The parameter names and defaults of the distribution types.
#[pyfunction]
fn argnames(name: &str) -> PyResult<Option<(Vec<&'static str>, Vec<&'static str>)>> {
    Ok(bela_stats::spec_argnames(class(name)?))
}

// -- distributions ----------------------------------------------------------

macro_rules! unary {
    ($name:ident, $method:ident) => {
        #[pyfunction]
        fn $name(d: &Bound<'_, PyAny>) -> PyResult<Out> {
            let d = require(d)?;
            done(ctx().$method(&d)).map(Out)
        }
    };
}

macro_rules! binary {
    ($name:ident, $method:ident) => {
        #[pyfunction]
        fn $name(d: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<Out> {
            let d = require(d)?;
            let x = arg(x)?;
            done(ctx().$method(&d, &x)).map(Out)
        }
    };
}

unary!(dist_set, dist_set);
binary!(dist_pdf, dist_pdf);
#[pyfunction]
fn dist_check(d: &Bound<'_, PyAny>) -> PyResult<()> {
    let d = require(d)?;
    done(ctx().dist_check(&d))
}

/// `dist.dict` of a finite distribution: a dict, or `Density(dist)`.
#[pyfunction]
fn dist_dict<'py>(py: Python<'py>, d: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let d = require(d)?;
    match done(ctx().finite_dist_dict(&d))? {
        DistDict::Dict(items) => pairs_dict(py, items, "dict"),
        DistDict::Density(e) => Out(e).into_pyobject(py),
    }
}

/// `pspace._density` of a finite space: the probabilities keyed by the
/// elements of the domain.
#[pyfunction]
fn finite_density<'py>(py: Python<'py>, ps: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let ps = require(ps)?;
    let items = done(ctx().finite_space_density(&ps))?;
    pairs_dict(py, items, "dict")
}

#[pyfunction]
fn finite_is_symbolic(d: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(ctx().finite_is_symbolic(&require(d)?))
}

#[pyfunction]
fn finite_low_high(d: &Bound<'_, PyAny>) -> PyResult<(Out, Out)> {
    let (l, h) = done(ctx().finite_low_high(&require(d)?))?;
    Ok((Out(l), Out(h)))
}

/// `(is_Continuous, is_Discrete, is_Finite)` of a compound distribution.
#[pyfunction]
fn compound_kind(d: &Bound<'_, PyAny>) -> PyResult<(bool, bool, bool)> {
    Ok(ctx().compound_kind(&require(d)?))
}

// -- domains ----------------------------------------------------------------

#[pyfunction]
fn domain_symbols(d: &Bound<'_, PyAny>) -> PyResult<Out> {
    let d = require(d)?;
    let c = ctx();
    done(c.domain_symbols(&d).and_then(|s| c.finite_set(s, true))).map(Out)
}

unary!(domain_set, domain_set);
unary!(domain_as_boolean, domain_as_boolean);

#[pyfunction]
#[pyo3(signature = (d, expr, variables = None))]
fn domain_compute_expectation(
    d: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    variables: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let d = require(d)?;
    let e = arg(expr)?;
    let vars = match variables {
        Some(v) if !v.is_none() => Some(exprs(v)?),
        _ => None,
    };
    done(ctx().domain_compute_expectation(&d, &e, vars.as_deref())).map(Out)
}

/// The elements of a finite domain: tuples of `(symbol, value)` pairs.
#[pyfunction]
fn domain_elements(d: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<(Out, Out)>>> {
    let d = require(d)?;
    let elems = done(ctx().finite_domain_elements(&d))?;
    Ok(elems
        .into_iter()
        .map(|e| e.into_iter().map(|(s, v)| (Out(s), Out(v))).collect())
        .collect())
}

#[pyfunction]
fn domain_test(d: &Bound<'_, PyAny>, elem: &Bound<'_, PyAny>) -> PyResult<bool> {
    let d = require(d)?;
    let mut pairs = vec![];
    for item in elem.try_iter()? {
        let item = item?;
        let s = item.get_item(0)?;
        let v = item.get_item(1)?;
        pairs.push((arg(&s)?, arg(&v)?));
    }
    done(ctx().finite_domain_test(&d, &pairs))
}

// -- probability spaces -----------------------------------------------------

unary!(pspace_domain, pspace_domain);
unary!(pspace_value, pspace_value);
unary!(pspace_distribution, pspace_distribution);
unary!(pspace_pdf, pspace_pdf);
unary!(pspace_set, pspace_set);

#[pyfunction]
fn pspace_symbols(ps: &Bound<'_, PyAny>) -> PyResult<Out> {
    let ps = require(ps)?;
    let c = ctx();
    done(c.pspace_symbols(&ps).and_then(|s| c.finite_set(s, true))).map(Out)
}

#[pyfunction]
fn pspace_values(ps: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let ps = require(ps)?;
    done(ctx().pspace_values(&ps)).map(outs)
}

/// `(is_Finite, is_Continuous, is_Discrete, is_real)`.
#[pyfunction]
fn pspace_kind(
    ps: &Bound<'_, PyAny>,
) -> PyResult<(Option<bool>, Option<bool>, Option<bool>, Option<bool>)> {
    let ps = require(ps)?;
    let c = ctx();
    Ok((
        c.pspace_is_finite(&ps),
        c.pspace_is_continuous(&ps),
        c.pspace_is_discrete(&ps),
        c.pspace_is_real(&ps),
    ))
}

#[pyfunction]
#[pyo3(signature = (ps, expr, rvs = None, evaluate = false))]
fn pspace_compute_expectation(
    ps: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    rvs: Option<&Bound<'_, PyAny>>,
    evaluate: bool,
) -> PyResult<Out> {
    let ps = require(ps)?;
    let e = arg(expr)?;
    let rvs = match rvs {
        Some(r) if !r.is_none() => Some(exprs(r)?),
        _ => None,
    };
    done(ctx().pspace_compute_expectation(&ps, &e, rvs.as_deref(), evaluate)).map(Out)
}

#[pyfunction]
fn pspace_compute_density<'py>(
    py: Python<'py>,
    ps: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let ps = require(ps)?;
    let e = arg(expr)?;
    density_out(
        py,
        done(ctx().pspace_compute_density(&ps, &e))?,
        "FiniteDensity",
    )
}

#[pyfunction]
fn pspace_compute_cdf<'py>(
    py: Python<'py>,
    ps: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let ps = require(ps)?;
    let e = arg(expr)?;
    density_out(py, done(ctx().pspace_compute_cdf(&ps, &e))?, "dict")
}

#[pyfunction]
fn pspace_compute_transform(
    ps: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    cf: bool,
) -> PyResult<Out> {
    let ps = require(ps)?;
    let e = arg(expr)?;
    done(ctx().pspace_compute_transform(&ps, &e, cf)).map(Out)
}

binary!(pspace_compute_quantile, pspace_compute_quantile);
binary!(pspace_probability, pspace_probability);
binary!(pspace_where, pspace_where);
binary!(pspace_conditional_space, pspace_conditional_space);

// -- symbolic probability ---------------------------------------------------

#[pyfunction]
#[pyo3(signature = (p, deep = true, evaluate = true))]
fn probability_doit(p: &Bound<'_, PyAny>, deep: bool, evaluate: bool) -> PyResult<Out> {
    let p = require(p)?;
    done(ctx().probability_doit(&p, StatsHints { deep, evaluate })).map(Out)
}

#[pyfunction]
#[pyo3(signature = (e, deep = true, evaluate = true))]
fn expectation_doit(e: &Bound<'_, PyAny>, deep: bool, evaluate: bool) -> PyResult<Out> {
    let e = require(e)?;
    done(ctx().expectation_doit(&e, StatsHints { deep, evaluate })).map(Out)
}

unary!(stats_expand, stats_expand);

#[pyfunction]
fn stats_rewrite(e: &Bound<'_, PyAny>, target: &str) -> PyResult<Option<Out>> {
    let e = require(e)?;
    done(ctx().stats_rewrite(&e, target)).map(|r| r.map(Out))
}

#[pyfunction]
fn stats_doit(e: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(e)?;
    done(ctx().doit(&e)).map(Out)
}

// -- rv_interface -----------------------------------------------------------

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(m, "stats", |s| {
        macro_rules! add {
            ($($f:ident),* $(,)?) => {
                $(s.add_function(wrap_pyfunction!($f, s)?)?;)*
            };
        }
        add!(
            new,
            markov_new,
            process_at,
            process_probability,
            process_expectation,
            ris_key,
            matrix_dist_dimension,
            markov_sample,
            dist_sample,
            multi_sample,
            do_sample,
            do_sample_pymc,
            sampled_query,
            sample,
            sample_iter,
            sampling_p,
            sampling_e,
            sampling_density,
            markov_index_of,
            matrix_dist_pdf,
            matrix_probability_shape,
            ensemble_density,
            ensemble_normalization,
            ensemble_joint_eigen,
            ensemble_level_spacing,
            multivariate_rv,
            joint_getitem,
            joint_component_count,
            dist_call,
            raw,
            rv,
            classes,
            argnames,
            dist_set,
            dist_pdf,
            dist_check,
            dist_dict,
            compound_kind,
            finite_density,
            finite_is_symbolic,
            finite_low_high,
            domain_symbols,
            domain_set,
            domain_as_boolean,
            domain_compute_expectation,
            domain_elements,
            domain_test,
            pspace_domain,
            pspace_value,
            pspace_distribution,
            pspace_pdf,
            pspace_set,
            pspace_symbols,
            pspace_values,
            pspace_kind,
            pspace_compute_expectation,
            pspace_compute_density,
            pspace_compute_cdf,
            pspace_compute_transform,
            pspace_compute_quantile,
            pspace_probability,
            pspace_where,
            pspace_conditional_space,
            probability_doit,
            expectation_doit,
            stats_expand,
            stats_rewrite,
            stats_doit,
        );
        let _ = PyList::empty(s.py());
        Ok(())
    })?;
    Ok(())
}

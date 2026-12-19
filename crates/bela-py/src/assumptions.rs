//! Bindings for `bela_assumptions` (the new-style assumptions: `Q`,
//! `ask`, `refine`), used by `python/sympy_bela/assumptions/`.
use bela_assumptions::prelude::RelationalContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_assumptions::ask::extract_all_facts;
use bela_assumptions::ask::mark_user_handlers;
use bela_assumptions::ask::set_user_hook;
use bela_assumptions::cnf::Cnf;
use bela_assumptions::facts::known_facts_dict;
use bela_assumptions::facts::{self};
use bela_assumptions::relational;
use bela_assumptions::satask::extract_predargs;
use bela_core::predicate::{Pred, PredRef, as_predicate};
use bela_core::{Error, Expr};

use super::{Out, ctx, err, exprs, require, stash, take_callback_error};

/// Map an error, with a Python exception raised in a callback first.
fn fail(e: Error) -> PyErr {
    match take_callback_error() {
        Err(p) => p,
        Ok(()) => err(e),
    }
}

fn done<T>(r: bela_core::Result<T>) -> PyResult<T> {
    let v = r.map_err(fail)?;
    take_callback_error()?;
    Ok(v)
}

fn pred(name: &str) -> PyResult<Pred> {
    bela_assumptions::slim_t1::predicate(name).map_err(|e| PyValueError::new_err(e.to_string()))
}

type PyClauses = Vec<Vec<(Out, bool)>>;

fn cnf_in(clauses: Vec<Vec<(Bound<'_, PyAny>, bool)>>) -> PyResult<Cnf> {
    let mut cnf = Cnf::default();
    for c in clauses {
        let mut cl = std::collections::BTreeSet::new();
        for (e, n) in c {
            cl.insert((require(&e)?, n));
        }
        cnf.clauses.insert(cl);
    }
    Ok(cnf)
}

fn cnf_out(cnf: Cnf) -> PyClauses {
    cnf.clauses
        .into_iter()
        .map(|c| c.into_iter().map(|(e, n)| (Out(e), n)).collect())
        .collect()
}

/// The built-in predicate `Q.<name>`.
#[pyfunction]
fn _predicate(name: &str) -> PyResult<Out> {
    Ok(Out(ctx().predicate(pred(name)?)))
}

/// The `Q` attribute of the built-in predicate of a SymPy class
/// (`"PositivePredicate"` is `"positive"`), or None.
#[pyfunction]
fn _predicate_name_of_class(name: &str) -> Option<&'static str> {
    Pred::from_class_name(name).map(Pred::name)
}

/// The name of a built-in predicate (`Q.positive` is `"positive"`), or
/// None for another expression.
#[pyfunction]
fn _predicate_name(p: &Bound<'_, PyAny>) -> PyResult<Option<&'static str>> {
    Ok(match as_predicate(&require(p)?) {
        Some(PredRef::Builtin(p)) => Some(p.name()),
        _ => None,
    })
}

/// The `Q` attributes of the built-in predicates, in SymPy's order.
#[pyfunction]
fn _predicate_names() -> Vec<&'static str> {
    Pred::ALL.iter().map(|p| p.name()).collect()
}

type BinrelInfo = bela_assumptions::slim_t1::RelationInfo;

/// `(is_reflexive, is_symmetric, reversed, negated)` of a binary
/// relation.
#[pyfunction]
fn _binrel_info(name: &str) -> PyResult<BinrelInfo> {
    bela_assumptions::slim_t1::relation_info(name)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// `Predicate(name)`.
#[pyfunction]
fn _undefined_predicate(name: &str) -> Out {
    Out(ctx().undefined_predicate(name))
}

/// `is_eq` (`ge` false) or `is_ge` (`ge` true) under the assumptions
/// (None for none).
#[pyfunction]
fn _compare_assuming(
    ge: bool,
    lhs: &Bound<'_, PyAny>,
    rhs: &Bound<'_, PyAny>,
    assumptions: Option<&Bound<'_, PyAny>>,
    global: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    let (l, r) = (require(lhs)?, require(rhs)?);
    let a = assumptions.map(require).transpose()?;
    let g = exprs(global)?;
    done(bela_assumptions::slim_t1::compare(
        ctx(),
        ge,
        &l,
        &r,
        a.as_ref(),
        &g,
    ))
}

/// `is_eq(lhs, rhs)` without assumptions.
#[pyfunction]
fn _is_eq(lhs: &Bound<'_, PyAny>, rhs: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    Ok(relational::is_eq(&require(lhs)?, &require(rhs)?))
}

/// `AssumptionsWrapper(expr, assumptions).is_<fact>`.
#[pyfunction]
fn _wrapped_fact(
    e: &Bound<'_, PyAny>,
    fact: &str,
    assumptions: &Bound<'_, PyAny>,
    global: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    let e = require(e)?;
    let a = require(assumptions)?;
    let g = exprs(global)?;
    let Some(fact) = bela_assumptions::slim_t1::fact_named(fact) else {
        return Ok(None);
    };
    done(ctx().wrapped_fact(&e, fact, Some(&a), &g))
}

/// `get_known_facts_dict()` as `(name, implied names, rejected names)`.
#[pyfunction]
fn _known_facts_dict() -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    known_facts_dict()
        .iter()
        .map(|(p, i, r)| {
            (
                p.name(),
                i.iter().map(|p| p.name()).collect(),
                r.iter().map(|p| p.name()).collect(),
            )
        })
        .collect()
}

/// `single_fact_lookup` on encoded clauses.
#[pyfunction]
fn _single_fact_lookup(
    py: Python<'_>,
    clauses: Vec<Vec<i64>>,
    nvars: usize,
    keys: Vec<i64>,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    py.detach(|| facts::single_fact_lookup(&clauses, nvars, &keys))
}

/// `_extract_all_facts(assump, exprs)`.
#[pyfunction]
fn _extract_all_facts(
    clauses: Vec<Vec<(Bound<'_, PyAny>, bool)>>,
    es: &Bound<'_, PyAny>,
) -> PyResult<PyClauses> {
    Ok(cnf_out(extract_all_facts(&cnf_in(clauses)?, &exprs(es)?)))
}

/// `extract_predargs(proposition, assumptions, context)`.
#[pyfunction]
fn _extract_predargs(
    prop: Vec<Vec<(Bound<'_, PyAny>, bool)>>,
    assumptions: Vec<Vec<(Bound<'_, PyAny>, bool)>>,
    context: Vec<Vec<(Bound<'_, PyAny>, bool)>>,
) -> PyResult<Vec<Out>> {
    let r = extract_predargs(&cnf_in(prop)?, &cnf_in(assumptions)?, &cnf_in(context)?);
    Ok(r.into_iter().map(Out).collect())
}

/// The class facts of `expr` (`class_fact_registry(expr)`).
#[pyfunction]
fn _class_facts(e: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    done(ctx().class_facts(&require(e)?)).map(|v| v.into_iter().map(Out).collect())
}

/// Install `hook(predicate, args, assumptions)`, which evaluates user
/// predicates and the user handlers of built-in ones: it returns
/// `NotImplemented` when no user handler applies.
#[pyfunction]
fn _set_assume_hook(hook: Py<PyAny>) {
    set_user_hook(Box::new(move |p: &Expr, args: &[Expr], a: &Expr| {
        crate::host_attach(|py| {
            let call = || -> PyResult<Option<Option<bool>>> {
                let pa: Vec<Out> = args.iter().cloned().map(Out).collect();
                let r = hook.call1(py, (Out(p.clone()), PyTuple::new(py, pa)?, Out(a.clone())))?;
                let r = r.bind(py);
                if r.is(py.NotImplemented()) {
                    return Ok(None);
                }
                if r.is_none() {
                    return Ok(Some(None));
                }
                Ok(Some(Some(r.is_truthy()?)))
            };
            call().map_err(|e| {
                stash(e);
                Error::NotImplemented("a Python handler raised".into())
            })
        })
    }));
}

/// Install `hook(expr, assumptions)`, which calls the `_eval_refine` of a
/// user class (None when it has none or it returns None).
#[pyfunction]
fn _set_refine_hook(hook: Py<PyAny>) {
    bela_assumptions::refine::set_refine_hook(Box::new(move |e: &Expr, a: &Expr| {
        crate::host_attach(|py| {
            let call = || -> PyResult<Option<Expr>> {
                let r = hook.call1(py, (Out(e.clone()), Out(a.clone())))?;
                let r = r.bind(py);
                if r.is_none() {
                    return Ok(None);
                }
                Ok(Some(require(r)?))
            };
            call().map_err(|e| {
                stash(e);
                Error::NotImplemented("a Python _eval_refine raised".into())
            })
        })
    }));
}

/// Note that user code registered handlers on `Q.<name>`.
#[pyfunction]
fn _mark_user_handlers(name: &str) -> PyResult<()> {
    mark_user_handlers(pred(name)?);
    Ok(())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_predicate, m)?)?;
    m.add_function(wrap_pyfunction!(_predicate_name_of_class, m)?)?;
    m.add_function(wrap_pyfunction!(_predicate_name, m)?)?;
    m.add_function(wrap_pyfunction!(_predicate_names, m)?)?;
    m.add_function(wrap_pyfunction!(_binrel_info, m)?)?;
    m.add_function(wrap_pyfunction!(_undefined_predicate, m)?)?;
    m.add_function(wrap_pyfunction!(_compare_assuming, m)?)?;
    m.add_function(wrap_pyfunction!(_is_eq, m)?)?;
    m.add_function(wrap_pyfunction!(_wrapped_fact, m)?)?;
    m.add_function(wrap_pyfunction!(_known_facts_dict, m)?)?;
    m.add_function(wrap_pyfunction!(_single_fact_lookup, m)?)?;
    m.add_function(wrap_pyfunction!(_extract_all_facts, m)?)?;
    m.add_function(wrap_pyfunction!(_extract_predargs, m)?)?;
    m.add_function(wrap_pyfunction!(_class_facts, m)?)?;
    m.add_function(wrap_pyfunction!(_set_assume_hook, m)?)?;
    m.add_function(wrap_pyfunction!(_mark_user_handlers, m)?)?;
    m.add_function(wrap_pyfunction!(_set_refine_hook, m)?)?;
    Ok(())
}

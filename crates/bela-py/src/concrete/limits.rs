//! `sympy.concrete.expr_with_limits` and `expr_with_intlimits`: the
//! construction of `Sum`, `Product` and `Integral` from their limits
//! (`_process_limits`), and the limit manipulations of `Sum` and
//! `Product` (`change_index`, `index`, `reorder`, `reorder_limit`,
//! `reverse_order`), bound by `python/sympy_bela/concrete`.
#[allow(unused_imports)]
use bela_concrete::prelude::*;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};

use crate::{Out, ctx, err, exprs};
use bela_core::Compound;
use bela_native::{Ctx, Op, Result as NativeResult, Value, ops::concrete};

fn run_constructor(
    c: &Ctx<'_>,
    op: &'static Op,
    function: Value,
    symbols: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> NativeResult<Value> {
    let args = bela_native::bind(
        op,
        std::iter::once(function).chain(symbols).collect(),
        kwargs,
    )?;
    op.run(c, &args)
}

/// `_process_limits(*symbols, discrete=None)`: `([Tuple, ...],
/// orientation)` (the shared kernel's `process_limits`).
#[pyfunction]
#[pyo3(name = "_process_limits", signature = (*symbols, discrete=None))]
fn process_limits_py(
    py: Python<'_>,
    symbols: &Bound<'_, PyTuple>,
    discrete: Option<bool>,
) -> PyResult<(Vec<Out>, i64)> {
    let (symbols, _) = crate::native::values(symbols, None)?;
    let (limits, orientation) = crate::native::with_ctx(py, |c| {
        bela_native::ops::concrete::process_limits(c, &symbols, discrete)
    })?;
    let out = limits
        .iter()
        .map(|l| ctx().tuple(l).map(Out).map_err(err))
        .collect::<PyResult<Vec<_>>>()?;
    Ok((out, orientation))
}

/// `ExprWithLimits.__new__` (SymPy's `_common_new`) of `Sum`, `Product`
/// and their subclasses: `cls(function, *symbols)` (the shared kernel's
/// `limits_new`).
#[pyfunction]
#[pyo3(signature = (cls, function, *symbols, **assumptions))]
fn limits_new<'py>(
    cls: &Bound<'py, PyType>,
    function: &Bound<'py, PyAny>,
    symbols: &Bound<'py, PyTuple>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = assumptions;
    let py = cls.py();
    let (kind, builtin) = match super::limits_kind(cls)? {
        Some(kind) => kind,
        None => (super::kind_of(&cls.name()?.to_string())?, true),
    };
    let (symbols, _) = crate::native::values(symbols, None)?;
    let function = crate::native::to_value(function)?;
    let r = crate::native::with_ctx(py, |c| match kind {
        Compound::Sum | Compound::Product => run_constructor(
            c,
            concrete::constructor_for(kind).expect("discrete limits constructor"),
            function,
            symbols,
            Vec::new(),
        ),
        _ => concrete::limits_new(c, kind, function, &symbols),
    })?;
    if !builtin
        && let bela_native::Value::Expr(e) = &r
        && matches!(e.node(), bela_core::Node::Compound(k, _) if *k == kind)
    {
        let args = PyTuple::new(py, e.args().iter().cloned().map(Out))?;
        return crate::core::basic::basic_new_from(cls, &args);
    }
    crate::native::value_to_py(py, r, None)
}

/// `Integral.__new__(cls, function, *symbols, **assumptions)` (the shared
/// kernel's `integral_new`).
#[pyfunction]
#[pyo3(signature = (cls, function, *symbols, **assumptions))]
fn integral_new<'py>(
    cls: &Bound<'py, PyType>,
    function: &Bound<'py, PyAny>,
    symbols: &Bound<'py, PyTuple>,
    assumptions: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let kind = super::kind_of(&cls.name()?.to_string())?;
    let (symbols, kw) = crate::native::values(symbols, assumptions)?;
    let function = crate::native::to_value(function)?;
    let r = crate::native::with_ctx(py, |c| match kind {
        Compound::Integral => run_constructor(c, &concrete::INTEGRAL_NEW, function, symbols, kw),
        _ => concrete::integral_new(c, kind, function, &symbols, kw)
            .map(|made| bela_native::ops::slim_t1_limits::claimed(c.core, kind, made)),
    })?;
    crate::native::value_to_py(py, r, None)
}

/// `change_index(var, trafo, newvar=None)`: substitute `var` by the
/// linear `trafo` (in terms of `newvar`) in the limit of `var`.
#[pyfunction]
#[pyo3(signature = (e, var, trafo, newvar=None))]
fn change_index<'py>(
    e: &Bound<'py, PyAny>,
    var: &Bound<'py, PyAny>,
    trafo: &Bound<'py, PyAny>,
    newvar: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let newvar = newvar.cloned().unwrap_or_else(|| py.None().into_bound(py));
    crate::native::call(
        py,
        "ExprWithIntLimits.change_index",
        &PyTuple::new(py, [e.clone(), var.clone(), trafo.clone(), newvar])?,
        None,
    )
    .map(|v| v.into_bound(py))
}

#[pyfunction]
fn index(e: &Bound<'_, PyAny>, x: &Bound<'_, PyAny>) -> PyResult<usize> {
    let py = e.py();
    let args = PyTuple::new(py, [e, x])?;
    crate::native::call(py, "ExprWithIntLimits.index", &args, None)?
        .bind(py)
        .extract()
}

#[pyfunction]
fn reorder_limit<'py>(
    e: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
    y: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    crate::native::call(
        py,
        "ExprWithIntLimits.reorder_limit",
        &PyTuple::new(py, [e.clone(), x.clone(), y.clone()])?,
        None,
    )
    .map(|v| v.into_bound(py))
}

#[pyfunction]
#[pyo3(signature = (e, *arg))]
fn reorder<'py>(e: &Bound<'py, PyAny>, arg: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let args = std::iter::once(e.clone())
        .chain(arg.iter())
        .collect::<Vec<_>>();
    crate::native::call(
        py,
        "ExprWithIntLimits.reorder",
        &PyTuple::new(py, args)?,
        None,
    )
    .map(|v| v.into_bound(py))
}

#[pyfunction]
#[pyo3(signature = (e, *indices))]
fn reverse_order<'py>(
    e: &Bound<'py, PyAny>,
    indices: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    e.call_method1("reverse_order", indices)
}

/// `_dummy_with_inherited_properties_concrete(limits)`.
#[pyfunction]
fn dummy_with_inherited(limits: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let xab = ctx().tuple(&exprs(limits)?).map_err(err)?;
    crate::core::symbol::with_assumptions(limits.py(), || {
        ctx()
            .dummy_with_inherited_pub(&xab)
            .map(|o| o.map(Out))
            .map_err(err)
    })
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(limits_new, m)?)?;
    m.add_function(wrap_pyfunction!(integral_new, m)?)?;
    m.add_function(wrap_pyfunction!(process_limits_py, m)?)?;
    crate::native::add_functions(m, &["eval_interval"])?;
    m.add_function(wrap_pyfunction!(change_index, m)?)?;
    m.add_function(wrap_pyfunction!(index, m)?)?;
    m.add_function(wrap_pyfunction!(reorder_limit, m)?)?;
    m.add_function(wrap_pyfunction!(reorder, m)?)?;
    m.add_function(wrap_pyfunction!(reverse_order, m)?)?;
    m.add_function(wrap_pyfunction!(dummy_with_inherited, m)?)?;
    Ok(())
}

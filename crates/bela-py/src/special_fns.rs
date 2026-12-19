//! Bindings for the special functions of `bela_special`:
//! the constructors of `hyper` and `meijerg` (with their `TupleArg`
//! parameters), their properties, and the polar helpers.
#[allow(unused_imports)]
use bela_simplify::prelude::*;
#[allow(unused_imports)]
use bela_special::prelude::*;

use pyo3::prelude::*;

use super::{Out, err, exprs, require, take_callback_error};
use pyo3::IntoPyObject;

fn done<T>(r: bela_core::Result<T>) -> PyResult<T> {
    take_callback_error()?;
    r.map_err(err)
}

/// `TupleArg(*args)`.
#[pyfunction]
fn make_tuple_arg(args: &Bound<'_, PyAny>) -> PyResult<Out> {
    let a = exprs(args)?;
    done(super::ctx().make_tuple_arg(&a)).map(Out)
}

/// `hyper(ap, bq, z, evaluate=...)`.
#[pyfunction]
fn hyper_new(
    ap: &Bound<'_, PyAny>,
    bq: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
    evaluate: bool,
) -> PyResult<Out> {
    let (ap, bq, z) = (exprs(ap)?, exprs(bq)?, require(z)?);
    done(
        z.context()
            .hyper_new_flags(&ap, &bq, &z, evaluate, super::evaluating()),
    )
    .map(Out)
}

/// `meijerg(an, aother, bm, bother, z, evaluate=...)`.
#[pyfunction]
fn meijerg_new(
    an: &Bound<'_, PyAny>,
    ap: &Bound<'_, PyAny>,
    bm: &Bound<'_, PyAny>,
    bq: &Bound<'_, PyAny>,
    z: &Bound<'_, PyAny>,
    evaluate: bool,
) -> PyResult<Out> {
    let (an, ap, bm, bq, z) = (exprs(an)?, exprs(ap)?, exprs(bm)?, exprs(bq)?, require(z)?);
    done(z.context().meijerg_new(&an, &ap, &bm, &bq, &z, evaluate)).map(Out)
}

/// A property of a `hyper` or `meijerg`: `radius_of_convergence`,
/// `convergence_statement`, `eta`, `nu` or `delta`.
#[pyfunction]
fn hyper_property(e: &Bound<'_, PyAny>, name: &str) -> PyResult<Out> {
    let e = require(e)?;
    done(bela_special::slim_ca1::hyper_property(&e, name)).map(Out)
}

/// The second-quantization properties of a `KroneckerDelta`:
/// `(is_above_fermi, is_below_fermi, is_only_above_fermi,
/// is_only_below_fermi, indices_contain_equal_information, second index
/// preferred)`.
#[pyfunction]
fn _kronecker_fermi(e: &Bound<'_, PyAny>) -> PyResult<[bool; 6]> {
    let e = require(e)?;
    e.context()
        .kronecker_fermi_properties(&e)
        .ok_or_else(|| pyo3::exceptions::PyTypeError::new_err("not a KroneckerDelta"))
}

/// `HyperRep_<name>._expr_small(*args)` (`n` None) or `_expr_big(*args,
/// n)`, or the `_minus` forms.
#[pyfunction]
#[pyo3(signature = (name, args, minus, n=None))]
fn _hyperrep_expr(
    name: &str,
    args: &Bound<'_, PyAny>,
    minus: bool,
    n: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let args = exprs(args)?;
    let n = n.map(require).transpose()?;
    done(super::ctx().hyperrep_expr(name, &args, minus, n.as_ref())).map(Out)
}

/// `HyperRep._eval_rewrite_as_nonrep()` (`nonrep`) or
/// `_eval_rewrite_as_nonrepsmall()` of `obj`, through its class methods
/// `_expr_small`, `_expr_small_minus`, `_expr_big` and `_expr_big_minus`.
#[pyfunction]
fn _hyperrep_rewrite<'py>(obj: &Bound<'py, PyAny>, nonrep: bool) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    crate::native::call(
        py,
        "slim_ca1_hyperrep_rewrite",
        &pyo3::types::PyTuple::new(
            py,
            [obj.clone(), nonrep.into_pyobject(py)?.to_owned().into_any()],
        )?,
        None,
    )
    .map(|v| v.into_bound(py))
}

/// `e.extract_branch_factor(allow_half)`.
#[pyfunction]
fn extract_branch_factor(e: &Bound<'_, PyAny>, allow_half: bool) -> PyResult<(Out, Out)> {
    let e = require(e)?;
    let (a, b) = done(e.context().branch_factor(&e, allow_half))?;
    Ok((Out(a), Out(b)))
}

/// `e.is_polar`.
#[pyfunction]
fn is_polar(e: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    let e = require(e)?;
    done(e.context().is_polar(&e))
}

/// `marcumq(m, a, b).rewrite(Integral, x=var)` or `.rewrite(Sum, k=var)`.
#[pyfunction]
#[pyo3(signature = (m, a, b, sum, var=None))]
fn marcumq_rewrite(
    m: &Bound<'_, PyAny>,
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    sum: bool,
    var: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    let (m, a, b) = (require(m)?, require(a)?, require(b)?);
    let v = var.map(require).transpose()?;
    done(m.context().marcumq_rewrite_as(&m, &a, &b, sum, v.as_ref())).map(Out)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(make_tuple_arg, m)?)?;
    m.add_function(wrap_pyfunction!(hyper_new, m)?)?;
    m.add_function(wrap_pyfunction!(meijerg_new, m)?)?;
    m.add_function(wrap_pyfunction!(hyper_property, m)?)?;
    m.add_function(wrap_pyfunction!(_kronecker_fermi, m)?)?;
    m.add_function(wrap_pyfunction!(_hyperrep_expr, m)?)?;
    m.add(
        "_hyperrep_eval",
        crate::native::function(m.as_any(), "_adapter.ar2._hyperrep_eval")?,
    )?;
    m.add_function(wrap_pyfunction!(_hyperrep_rewrite, m)?)?;
    m.add_function(wrap_pyfunction!(extract_branch_factor, m)?)?;
    m.add_function(wrap_pyfunction!(is_polar, m)?)?;
    m.add_function(wrap_pyfunction!(marcumq_rewrite, m)?)?;
    Ok(())
}

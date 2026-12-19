//! The matrix expression classes' methods (`sympy_bela.matrices.expressions`),
//! each a call into `bela_matrices::expressions`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use bela_core::Expr;
use bela_core::matrix_node as immutable;
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::blockmatrix;
use bela_matrices::expressions::matexpr;
use bela_matrices::expressions::{self as mx};

use crate::{Out, ctx, err, require};

fn exprs(xs: &[Bound<'_, PyAny>]) -> PyResult<Vec<Expr>> {
    xs.iter().map(require).collect()
}

/// MatrixSymbol.__new__: validate natively, retaining an inherited host class.
#[pyfunction]
fn _mat_symbol_new<'py>(
    cls: &Bound<'py, pyo3::types::PyType>,
    args: Vec<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let value = mx::new::construct(
        ctx(),
        MatClass::MatrixSymbol,
        exprs(&args)?,
        mx::new::Options::default(),
    )
    .map_err(err)?;
    let base = py
        .import("sympy_bela.matrices.expressions.matexpr")?
        .getattr("MatrixSymbol")?;
    if cls.is(&base) {
        return Out(value).into_pyobject(py);
    }
    let handle = crate::core::basic::opaque_handle(cls)?;
    crate::opaque::opaque_new_exprs(
        py,
        handle.cast::<crate::opaque::PyOpaqueClass>()?.get(),
        value.args(),
    )
}

/// MatrixExpr's default `_eval_derivative`; unknown subclasses return None.
#[pyfunction]
fn _mat_eval_derivative(e: &Bound<'_, PyAny>, s: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let result = mx::derivative::eval_derivative(&require(e)?, &require(s)?);
    crate::take_callback_error()?;
    result.map(|r| r.map(Out)).map_err(err)
}

/// `ImmutableDenseMatrix(rows, cols, entries)` from the entries in
/// row-major order.
#[pyfunction]
fn _imm_new(rows: usize, cols: usize, entries: Vec<Bound<'_, PyAny>>) -> PyResult<Out> {
    immutable::new(ctx(), rows, cols, exprs(&entries)?)
        .map(Out)
        .map_err(err)
}

/// The entries of an `ImmutableDenseMatrix`, in row-major order.
#[pyfunction]
fn _imm_flat(e: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let m = immutable::to_matrix(&require(e)?).map_err(err)?;
    Ok(m.data.into_iter().map(Out).collect())
}

/// `e.shape`.
#[pyfunction]
fn _mat_shape(e: &Bound<'_, PyAny>) -> PyResult<(Out, Out)> {
    let (r, c) = mx::shape(&require(e)?).map_err(err)?;
    Ok((Out(r), Out(c)))
}

/// `e.is_square`.
#[pyfunction]
fn _mat_is_square(e: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    mx::is_square(&require(e)?).map_err(err)
}

/// `e.is_Identity`.
#[pyfunction]
fn _mat_is_identity(e: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    Ok(mx::special::is_identity(&require(e)?))
}

/// `e[i, j]`.
#[pyfunction]
fn _mat_getitem(e: &Bound<'_, PyAny>, i: &Bound<'_, PyAny>, j: &Bound<'_, PyAny>) -> PyResult<Out> {
    matexpr::getitem(&require(e)?, &require(i)?, &require(j)?)
        .map(Out)
        .map_err(err)
}

/// `e[k]`.
#[pyfunction]
fn _mat_getitem_flat(e: &Bound<'_, PyAny>, k: &Bound<'_, PyAny>) -> PyResult<Out> {
    matexpr::getitem_flat(&require(e)?, &require(k)?)
        .map(Out)
        .map_err(err)
}

/// `e._entry(i, j)`.
#[pyfunction]
fn _mat_entry(e: &Bound<'_, PyAny>, i: &Bound<'_, PyAny>, j: &Bound<'_, PyAny>) -> PyResult<Out> {
    matexpr::entry(&require(e)?, &require(i)?, &require(j)?)
        .map(Out)
        .map_err(err)
}

/// `BlockMatrix(rows)`.
#[pyfunction]
fn _block_new(rows: Vec<Vec<Bound<'_, PyAny>>>) -> PyResult<Out> {
    let rows = rows
        .iter()
        .map(|r| exprs(r))
        .collect::<PyResult<Vec<_>>>()?;
    blockmatrix::new(ctx(), rows).map(Out).map_err(err)
}

/// `(B.rowblocksizes, B.colblocksizes)`.
#[pyfunction]
fn _block_sizes(e: &Bound<'_, PyAny>) -> PyResult<(Vec<Out>, Vec<Out>)> {
    let (r, c) = blockmatrix::block_sizes(&require(e)?).map_err(err)?;
    Ok((
        r.into_iter().map(Out).collect(),
        c.into_iter().map(Out).collect(),
    ))
}

/// `e` as an instance of `cls`, a Python subclass of its class (as
/// `class Foo(ImmutableDenseMatrix)` makes).
#[pyfunction]
fn _mat_as_class<'py>(
    cls: &Bound<'py, pyo3::types::PyType>,
    e: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    if !cls.is_subclass(&e.get_type())? {
        return Err(PyValueError::new_err(
            "not a subclass of the expression's class",
        ));
    }
    crate::new_instance(e.py(), cls, require(e)?)
}

/// `e.expand(kroneckerproduct=kron)` of a matrix expression.
#[pyfunction]
#[pyo3(signature = (e, kron=false))]
fn _mat_expand(e: &Bound<'_, PyAny>, kron: bool) -> PyResult<Out> {
    mx::expand::expand(&require(e)?, kron).map(Out).map_err(err)
}

/// `_mat_init_dict(Dict)`: the class of an `ImmutableSparseMatrix`'s
/// entries, for the sparse matrices the core builds.
#[pyfunction]
fn _mat_init_dict(cls: &Bound<'_, pyo3::types::PyType>) -> PyResult<()> {
    crate::native::shared_map::initialize_matrix_snapshot(cls.py())?;
    let dict = cls.getattr("__dict__")?;
    let h = match dict.get_item("_bela_class") {
        Ok(h) => h,
        Err(_) => cls
            .py()
            .import("sympy_bela.core.basic")?
            .getattr("_opaque_register")?
            .call1((cls,))?,
    };
    let h = h.cast::<crate::opaque::PyOpaqueClass>()?;
    immutable::set_dict_class(h.get().class().clone());
    Ok(())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mat_expand, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_as_class, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_symbol_new, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_eval_derivative, m)?)?;
    m.add_function(wrap_pyfunction!(_imm_new, m)?)?;
    m.add_function(wrap_pyfunction!(_imm_flat, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_shape, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_is_square, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_is_identity, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_getitem, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_getitem_flat, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_entry, m)?)?;
    m.add_function(wrap_pyfunction!(_block_new, m)?)?;
    m.add_function(wrap_pyfunction!(_block_sizes, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_init_dict, m)?)?;
    Ok(())
}

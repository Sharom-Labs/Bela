//! `sympy.core.containers`: the methods of `Tuple` that SymPy defines in
//! Python (construction, indexing, concatenation, repetition, equality
//! with a Python tuple). `python/sympy_bela/core/containers.py` binds them.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple};

use crate::core::sympify::sympify_value;
use crate::{Out, ctx, err, require};
use bela_core::Expr;

/// `Tuple(*items)` of objects that are already expressions.
fn tuple_of<'py>(
    py: Python<'py>,
    items: impl IntoIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let items = items
        .into_iter()
        .map(|a| {
            if a.is_instance_of::<pyo3::types::PyList>() {
                crate::core::sympify::raw_object::hold(&sympify_value(&a)?)
            } else {
                require(&a)
            }
        })
        .collect::<PyResult<Vec<_>>>()?;
    Out(ctx().tuple(&items).map_err(err)?).into_pyobject(py)
}

/// `Tuple.__new__(cls, *args, sympify=True, **kwargs)`: the arguments
/// sympified (SymPy's `Tuple` ignores other keywords, as `evaluate`, which
/// unpickling passes).
#[pyfunction]
#[pyo3(signature = (_cls, *args, **kwargs))]
fn tuple_new<'py>(
    _cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = args.py();
    // `sympify=False` keeps the arguments as given; of non-Basic ones, a
    // string stays a Python `str`.
    let keep = match kwargs.map(|k| k.get_item("sympify")).transpose()?.flatten() {
        Some(v) => !v.is_truthy()?,
        None => false,
    };
    let raw = |a: &Bound<'py, PyAny>| -> PyResult<Option<Expr>> {
        match a.cast::<pyo3::types::PyString>() {
            Ok(s) if keep => Ok(Some(bela_core::raw::raw_str(ctx(), s.to_str()?))),
            _ => Ok(None),
        }
    };
    // A user subclass gets instances of its own (`Basic.__new__`).
    if !crate::core::basic::is_core(_cls)? {
        let mut all = vec![_cls.clone()];
        for a in args.iter() {
            all.push(sympify_value(&a)?);
        }
        return crate::core::classes::basic(py)?
            .getattr("__new__")?
            .call1(PyTuple::new(py, all)?);
    }
    let mut items = Vec::with_capacity(args.len());
    for a in args.iter() {
        items.push(match raw(&a)? {
            Some(e) => e,
            // Any other object (a number, a dict, a callable) stays itself,
            // as in SymPy.
            None if keep && a.cast::<crate::PyExpr>().is_err() => {
                match crate::core::sympify::function_class::function_ref(&a)? {
                    Some(f) => bela_core::raw::function_class(ctx(), &f),
                    None => crate::core::sympify::raw_object::hold(&a)?,
                }
            }
            None => {
                if a.is_instance_of::<pyo3::types::PyList>() {
                    crate::core::sympify::raw_object::hold(&sympify_value(&a)?)?
                } else {
                    crate::core::sympify::function_class::sympify_arg(&a)?
                }
            }
        });
    }
    let e = ctx().tuple(&items).map_err(err)?;
    // SymPy's `Tuple` isn't cached: each call makes a new object (`Tuple(x)
    // is not Tuple(x)`), holding the objects it is given, which matters for
    // instances of user classes, of which several objects may live.
    crate::wrappers::fresh(py, e)
}

/// `t[i]`: an argument, or a `Tuple` of a slice of them.
#[pyfunction]
fn tuple_getitem<'py>(t: &Bound<'py, PyAny>, i: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let kw = PyDict::new(t.py());
    kw.set_item("_build", builder(t.py())?)?;
    call(
        t.py(),
        "Tuple.__getitem__",
        [t.clone(), i.clone()],
        Some(&kw),
    )
}

/// `t + other` for a `Tuple` or a Python tuple `other` (with `reflected`,
/// `other + t`); NotImplemented otherwise.
#[pyfunction]
fn tuple_add<'py>(
    t: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    reflected: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = t.py();
    let kw = PyDict::new(py);
    kw.set_item("_build", builder(py)?)?;
    call(
        py,
        "Tuple.__add__",
        [
            t.clone(),
            other.clone(),
            reflected.into_pyobject(py)?.to_owned().into_any(),
        ],
        Some(&kw),
    )
}

/// `t == other`: structural equality with an expression, else the
/// arguments compared with `other` (so `Tuple(1, 2) == (1, 2)`).
#[pyfunction]
fn tuple_eq<'py>(t: &Bound<'py, PyAny>, other: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call(t.py(), "Tuple.__eq__", [t.clone(), other.clone()], None)
}

/// `t * n` (and `n * t`): the arguments repeated `n` times.
#[pyfunction]
fn tuple_mul<'py>(t: &Bound<'py, PyAny>, n: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call(t.py(), "Tuple.__mul__", [t.clone(), n.clone()], None)
}

/// A function decorated with `tuple_wrapper`: its tuple arguments are
/// passed as `Tuple`s.
#[pyclass(
    dict,
    frozen,
    module = "sympy_bela.core.containers",
    name = "wrap_tuples"
)]
struct TupleWrapped {
    method: Py<PyAny>,
}

#[pymethods]
impl TupleWrapped {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, pyo3::types::PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        call(
            py,
            "_core_wrap_tuples_call",
            std::iter::once(self.method.bind(py).clone()).chain(args.iter()),
            kwargs,
        )
    }
}

// `tuple_wrapper(method)`: `method` with its tuple arguments made
// `Tuple`s.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__containers__tuple_wrapper!()]
#[pyfunction]
fn tuple_wrapper(method: Py<PyAny>) -> TupleWrapped {
    TupleWrapped { method }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<TupleWrapped>()?;
    m.add_function(wrap_pyfunction!(tuple_wrapper, m)?)?;
    m.add_function(wrap_pyfunction!(tuple_new, m)?)?;
    m.add_function(wrap_pyfunction!(tuple_getitem, m)?)?;
    m.add_function(wrap_pyfunction!(tuple_add, m)?)?;
    m.add_function(wrap_pyfunction!(tuple_eq, m)?)?;
    m.add_function(wrap_pyfunction!(tuple_mul, m)?)?;
    Ok(())
}

#[pyfunction]
#[pyo3(signature = (*args))]
fn tuple_build<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyAny>> {
    tuple_of(args.py(), args.iter())
}

fn builder(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(CELL
        .get_or_try_init(py, || {
            wrap_pyfunction!(tuple_build, py).map(|f| f.into_any().unbind())
        })?
        .bind(py))
}

fn call<'py>(
    py: Python<'py>,
    name: &str,
    values: impl IntoIterator<Item = Bound<'py, PyAny>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(py, name, values, kwargs)
}

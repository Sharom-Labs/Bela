//! `sympy.core.decorators`: the decorators of binary methods that sympify
//! the second operand (`_sympifyit`, `sympify_return` with
//! `sympify_method_args`) or defer to an operand of higher
//! `_op_priority` (`call_highest_priority`).
//!
//! A decorated method is a [`Wrapper`]: callable with the two operands,
//! bound as a method when looked up on an instance, and carrying the
//! wrapped function's name and docstring (`functools.update_wrapper`).

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyAssertionError, PyLookupError, PyRuntimeError};
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyTuple, PyType};

use super::numbers::is_sympify_error;
use super::sympify::sympify_strict;

/// What a wrapper does before calling the function.
enum Kind {
    /// `_sympifyit(arg, retval)`: sympify the operand; without `retval`
    /// a failure raises, with it `retval` is returned (and an operand
    /// with an `_op_priority` is passed as it is).
    Sympifyit { retval: Option<Py<PyAny>> },
    /// `call_highest_priority(method)`: an operand of higher
    /// `_op_priority` handles the operation with its `method`.
    Priority { method: String },
    /// `sympify_return([(name, cls)], retval)`: `retval` unless the
    /// sympified operand is a `cls`.
    Return {
        expected: Py<PyAny>,
        retval: Py<PyAny>,
    },
}

/// A decorated binary method.
#[pyclass(dict, frozen, module = "sympy_bela.core.decorators", name = "_wrapper")]
pub(crate) struct Wrapper {
    func: Py<PyAny>,
    kind: Kind,
}

fn has_priority(b: &Bound<'_, PyAny>) -> PyResult<bool> {
    b.has_attr(pyo3::intern!(b.py(), "_op_priority"))
}

/// `sympify(b, strict=True)`, or None if that fails with a SympifyError.
fn try_sympify<'py>(b: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    match sympify_strict(b) {
        Ok(v) => Ok(Some(v)),
        Err(e) if is_sympify_error(b.py(), &e)? => Ok(None),
        Err(e) => Err(e),
    }
}

#[pymethods]
impl Wrapper {
    fn __call__<'py>(
        &self,
        a: &Bound<'py, PyAny>,
        b: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = a.py();
        let func = self.func.bind(py);
        match &self.kind {
            Kind::Sympifyit { retval: None } => func.call1((a, sympify_strict(b)?)),
            Kind::Sympifyit {
                retval: Some(retval),
            } => {
                let r = (|| {
                    let b = if has_priority(b)? {
                        b.clone()
                    } else {
                        sympify_strict(b)?
                    };
                    func.call1((a, b))
                })();
                match r {
                    Err(e) if is_sympify_error(py, &e)? => Ok(retval.bind(py).clone()),
                    r => r,
                }
            }
            Kind::Priority { method } => {
                if has_priority(b)? {
                    let attr = pyo3::intern!(py, "_op_priority");
                    if b.getattr(attr)?.gt(a.getattr(attr)?)? {
                        match b.getattr(method.as_str()) {
                            Ok(f) if !f.is_none() => return f.call1((a,)),
                            Ok(_) => {}
                            Err(e)
                                if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) => {}
                            Err(e) => return Err(e),
                        }
                    }
                }
                func.call1((a, b))
            }
            Kind::Return { expected, retval } => {
                let b = if has_priority(b)? {
                    b.clone()
                } else {
                    match try_sympify(b)? {
                        Some(b) => b,
                        None => return Ok(retval.bind(py).clone()),
                    }
                };
                if !b.is_instance(expected.bind(py))? {
                    return Ok(retval.bind(py).clone());
                }
                func.call1((a, b))
            }
        }
    }

    /// Bound as a method on an instance.
    fn __get__<'py>(
        slf: &Bound<'py, Self>,
        obj: Option<&Bound<'py, PyAny>>,
        _owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match obj.filter(|o| !o.is_none()) {
            None => Ok(slf.clone().into_any()),
            Some(o) => slf
                .py()
                .import("types")?
                .getattr("MethodType")?
                .call1((slf, o)),
        }
    }
}

/// A [`Wrapper`] of `func`, with its name and docstring.
fn wrap<'py>(func: &Bound<'py, PyAny>, kind: Kind) -> PyResult<Bound<'py, PyAny>> {
    let py = func.py();
    let w = Bound::new(
        py,
        Wrapper {
            func: func.clone().unbind(),
            kind,
        },
    )?;
    py.import("functools")?
        .getattr("update_wrapper")?
        .call1((&w, func))
}

/// `func.__code__.co_argcount` and `co_varnames`.
fn code<'py>(func: &Bound<'py, PyAny>) -> PyResult<(usize, Bound<'py, PyTuple>)> {
    let code = func.getattr("__code__")?;
    Ok((
        code.getattr("co_argcount")?.extract()?,
        code.getattr("co_varnames")?.cast_into()?,
    ))
}

/// `_sympifyit_wrap(func, arg, retval)`: `func(a, b)` with `b`
/// sympified (strictly). On failure `retval` is returned if given (and a
/// `b` with an `_op_priority` is passed as it is), else SympifyError
/// raised.
#[pyfunction]
#[pyo3(name = "_sympifyit_wrap", signature = (func, arg, retval=None))]
fn sympifyit_wrap<'py>(
    func: &Bound<'py, PyAny>,
    arg: &str,
    retval: Option<Py<PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let (argcount, names) = code(func)?;
    if argcount == 0 {
        return Err(PyLookupError::new_err("func not found"));
    }
    // only b is sympified
    if names.get_item(1)?.extract::<String>()? != arg {
        return Err(PyAssertionError::new_err(()));
    }
    let retval = retval.filter(|r| !r.is_none(func.py()));
    wrap(func, Kind::Sympifyit { retval })
}

/// `_sympifyit(arg, retval)`: the decorator `_sympifyit_wrap(func, arg,
/// retval)`.
#[pyfunction]
#[pyo3(name = "_sympifyit", signature = (arg, retval=None))]
fn sympifyit<'py>(
    py: Python<'py>,
    arg: String,
    retval: Option<Py<PyAny>>,
) -> PyResult<Bound<'py, PyCFunction>> {
    PyCFunction::new_closure(
        py,
        None,
        None,
        move |args: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| {
            let func = args.get_item(0)?;
            let retval = retval.as_ref().map(|r| r.clone_ref(args.py()));
            sympifyit_wrap(&func, &arg, retval).map(Bound::unbind)
        },
    )
}

// `call_highest_priority(method_name)`: a decorator of binary methods
// deferring to `other.method_name(self)` when `other` has a higher
// `_op_priority`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__decorators__call_highest_priority!()]
#[pyfunction]
fn call_highest_priority(py: Python<'_>, method_name: String) -> PyResult<Bound<'_, PyCFunction>> {
    PyCFunction::new_closure(
        py,
        None,
        None,
        move |args: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| {
            let func = args.get_item(0)?;
            wrap(
                &func,
                Kind::Priority {
                    method: method_name.clone(),
                },
            )
            .map(Bound::unbind)
        },
    )
}

/// A `sympify_return` method waiting for `sympify_method_args`.
#[pyclass(
    frozen,
    module = "sympy_bela.core.decorators",
    name = "_SympifyWrapper"
)]
pub(crate) struct SympifyWrapper {
    #[pyo3(get)]
    func: Py<PyAny>,
    #[pyo3(get)]
    args: Py<PyTuple>,
}

#[pymethods]
impl SympifyWrapper {
    #[new]
    fn new(func: Py<PyAny>, args: Py<PyTuple>) -> Self {
        SympifyWrapper { func, args }
    }

    /// The method of `cls`: its expected class may be named by the string
    /// `cls.__name__`.
    fn make_wrapped<'py>(&self, cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyAny>> {
        let py = cls.py();
        let func = self.func.bind(py);
        let (parameters, retval): (Bound<'_, PyAny>, Bound<'_, PyAny>) =
            self.args.bind(py).extract()?;
        let parameters: Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)> = parameters.extract()?;
        let [(parameter, mut expected)]: [(Bound<'_, PyAny>, Bound<'_, PyAny>); 1] =
            parameters.try_into().map_err(|p: Vec<_>| {
                crate::cpython_messages::value_error(format!(
                    "too many values to unpack (expected 1, got {})",
                    p.len()
                ))
            })?;
        if expected.eq(cls.name()?)? {
            expected = cls.clone().into_any();
        }
        let (argcount, names) = code(func)?;
        if argcount != 2 {
            return Err(PyRuntimeError::new_err(
                "sympify_return can only be used with 2 argument functions",
            ));
        }
        if !names.get_item(1)?.eq(&parameter)? {
            return Err(PyRuntimeError::new_err(format!(
                "parameter name mismatch \"{}\" in {}",
                parameter.str()?,
                func.getattr("__name__")?.str()?
            )));
        }
        wrap(
            func,
            Kind::Return {
                expected: expected.unbind(),
                retval: retval.unbind(),
            },
        )
    }
}

// `sympify_return(*args)`: `@sympify_return([('other', Type)], retval)`
// makes the method's argument sympified strictly, and `retval` returned
// when that fails or gives something other than a `Type`. The class must
// be decorated with `sympify_method_args`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__decorators__sympify_return!()]
#[pyfunction]
#[pyo3(signature = (*args))]
fn sympify_return<'py>(args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyCFunction>> {
    let py = args.py();
    let args = args.clone().unbind();
    PyCFunction::new_closure(
        py,
        None,
        None,
        move |a: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| {
            let py = a.py();
            Ok::<_, PyErr>(SympifyWrapper {
                func: a.get_item(0)?.unbind(),
                args: args.clone_ref(py),
            })
        },
    )
}

// Class decorator completing the `sympify_return` methods of `cls`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__decorators__sympify_method_args!()]
#[pyfunction]
fn sympify_method_args<'py>(cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyType>> {
    let items: Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)> = cls
        .getattr("__dict__")?
        .call_method0("items")?
        .try_iter()?
        .map(|kv| kv?.extract())
        .collect::<PyResult<_>>()?;
    for (name, obj) in items {
        if let Ok(w) = obj.cast::<SympifyWrapper>() {
            cls.setattr(
                name.cast::<pyo3::types::PyString>()?,
                w.get().make_wrapped(cls)?,
            )?;
        }
    }
    Ok(cls.clone())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Wrapper>()?;
    m.add_class::<SympifyWrapper>()?;
    m.add_function(wrap_pyfunction!(sympifyit_wrap, m)?)?;
    m.add_function(wrap_pyfunction!(sympifyit, m)?)?;
    m.add_function(wrap_pyfunction!(call_highest_priority, m)?)?;
    m.add_function(wrap_pyfunction!(sympify_return, m)?)?;
    m.add_function(wrap_pyfunction!(sympify_method_args, m)?)?;
    Ok(())
}

//! Pickling of `Basic` and `Atom`, and `Atom.xreplace`.

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};

/// Whether `obj` is an instance of a user class (an opaque node).
#[pyfunction]
fn is_user(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(crate::kind_name(&obj.cast::<crate::PyExpr>()?.get().inner) == "UserClass")
}

/// `_rebuild(cls, args)`: `cls(*args, evaluate=False)`, what a pickled
/// expression is rebuilt with; for a class whose constructor takes no
/// `evaluate` (`Limit`, `ComplexRootOf`, ...), `cls(*args)`, as SymPy's
/// `copyreg.__newobj__` does.
#[pyfunction]
fn _rebuild<'py>(
    cls: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let kwargs = PyDict::new(py);
    kwargs.set_item("evaluate", false)?;
    match cls.call(args, Some(&kwargs)) {
        Err(e)
            if e.is_instance_of::<PyTypeError>(py)
                && e.value(py).to_string().contains("'evaluate'") =>
        {
            cls.call1(args)
        }
        r => r,
    }
}

/// `Basic.__reduce__`: `(_rebuild, (cls, args))`; for a user class, as
/// SymPy's `Basic.__reduce_ex__`, the class applied to the args, with the
/// state `__getstate__` gives (`Basic`'s is None: a new object of the
/// class has no attributes but those its constructor sets).
#[pyfunction]
fn reduce<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    if let Some(rv) = subclass_newargs(obj)? {
        return Ok(rv);
    }
    let py = obj.py();
    let cls = obj.get_type().into_any();
    let args = obj.getattr(pyo3::intern!(py, "args"))?;
    if is_user(obj)? {
        let state = obj.call_method0(pyo3::intern!(py, "__getstate__"))?;
        let state = if state.is_truthy()? {
            state
        } else {
            py.None().into_bound(py)
        };
        return PyTuple::new(py, [cls, args, state]);
    }
    static REBUILD: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let rebuild = REBUILD.get_or_try_init(py, || {
        // the module's own function, which pickle finds by name
        Ok::<_, PyErr>(
            py.import("sympy_bela._sympy_bela.core.basic")?
                .getattr("_rebuild")?
                .unbind(),
        )
    })?;
    PyTuple::new(
        py,
        [
            rebuild.bind(py).clone(),
            PyTuple::new(py, [cls, args])?.into_any(),
        ],
    )
}

/// `Atom.__reduce__`: `(cls, args)` (`Basic.__getnewargs__`), or
/// `Basic`'s for a user class.
#[pyfunction]
fn atom_reduce<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    if is_user(obj)? {
        return reduce(obj);
    }
    if let Some(rv) = subclass_newargs(obj)? {
        return Ok(rv);
    }
    let py = obj.py();
    let args = obj.getattr(pyo3::intern!(py, "args"))?;
    PyTuple::new(py, [obj.get_type().into_any(), args])
}

/// SymPy pickles through `object.__reduce_ex__`, so a subclass defining
/// `__getnewargs_ex__` or `__getnewargs__` (below the bela class whose
/// `__reduce__` is in use) is rebuilt by `cls.__new__(cls, *args,
/// **kwargs)` with those.
pub(crate) fn subclass_newargs<'py>(
    obj: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyTuple>>> {
    let py = obj.py();
    let cls = obj.get_type();
    for klass in cls.mro().iter() {
        let d = klass.getattr(pyo3::intern!(py, "__dict__"))?;
        if d.contains(pyo3::intern!(py, "__reduce__"))? {
            return Ok(None);
        }
        let (args, kwargs) = if d.contains(pyo3::intern!(py, "__getnewargs_ex__"))? {
            let r = obj.call_method0(pyo3::intern!(py, "__getnewargs_ex__"))?;
            (r.get_item(0)?, r.get_item(1)?)
        } else if d.contains(pyo3::intern!(py, "__getnewargs__"))? {
            (
                obj.call_method0(pyo3::intern!(py, "__getnewargs__"))?,
                PyDict::new(py).into_any(),
            )
        } else {
            continue;
        };
        return reduce_newobj(cls, args.cast_into()?, kwargs.cast_into()?, obj).map(Some);
    }
    Ok(None)
}

/// Construct a subclass via __new__ alone, restoring only its custom state.
pub(crate) fn reduce_newobj<'py>(
    cls: Bound<'py, PyType>,
    args: Bound<'py, PyTuple>,
    kwargs: Bound<'py, PyDict>,
    obj: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyTuple>> {
    let rv = crate::naming::newobj_ex(cls.into_any(), args.into_any(), kwargs.into_any())?;
    match subclass_state(obj)? {
        Some(state) => PyTuple::new(obj.py(), [rv.get_item(0)?, rv.get_item(1)?, state]),
        None => Ok(rv),
    }
}

/// The state a subclass's own `__getstate__` returns (SymPy's `Basic`
/// returns None, so only a subclass's override carries one).
fn subclass_state<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = obj.py();
    let basic = crate::core::classes::basic(py)?;
    for klass in obj.get_type().mro().iter() {
        if klass.is(&basic) {
            break;
        }
        if klass
            .getattr(pyo3::intern!(py, "__dict__"))?
            .contains(pyo3::intern!(py, "__getstate__"))?
        {
            let state = obj.call_method0(pyo3::intern!(py, "__getstate__"))?;
            return Ok((!state.is_none()).then_some(state));
        }
    }
    Ok(None)
}

/// `Basic.__setstate__(state)`: each item of `state` set as an attribute
/// (what pickles of older SymPy versions carry).
#[pyfunction]
fn setstate(obj: &Bound<'_, PyAny>, state: &Bound<'_, PyAny>) -> PyResult<()> {
    if state.is_none() {
        return Ok(());
    }
    for (k, v) in state.cast::<PyDict>()?.iter() {
        obj.setattr(k.cast_into::<pyo3::types::PyString>()?, v)?;
    }
    Ok(())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_rebuild, m)?)?;
    m.add_function(wrap_pyfunction!(is_user, m)?)?;
    m.add_function(wrap_pyfunction!(reduce, m)?)?;
    m.add_function(wrap_pyfunction!(atom_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(setstate, m)?)?;
    Ok(())
}

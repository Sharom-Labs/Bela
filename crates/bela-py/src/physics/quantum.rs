//! Bindings of `sympy.physics.quantum`: registering the Python classes,
//! constructing instances, their attributes and the module's functions,
//! and the host the core calls a user's methods through. The algorithms
//! are in `bela_physics::quantum`.
#[allow(unused_imports)]
use bela_physics::prelude::*;

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyNotImplementedError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple, PyType};
use bela_core::opaque::OpaqueClass;
use bela_core::{Error, Expr};
use bela_physics::quantum as q;
use bela_physics::quantum::Opts;
use bela_physics::quantum::QArg;
use bela_physics::quantum::QRole;
use bela_physics::quantum::QuantumHost;
use bela_physics::quantum::q_exception;

use crate::core::basic::opaque_handle;
use crate::opaque::{PyOpaqueClass, py_class};
use crate::{Out, convert, err, require};

/// A quantum error as its Python exception class.
pub(crate) fn q_err(e: Error) -> PyErr {
    let Some(x) = q_exception(&e) else {
        return err(e);
    };
    crate::host_attach(|py| {
        let made = (|| -> PyResult<PyErr> {
            let module = PyModule::import(py, "sympy_bela.physics.quantum.hilbert")?;
            let cls = module.getattr(format!("{:?}", x.kind))?;
            Ok(PyErr::from_value(cls.call1((x.message.clone(),))?))
        })();
        made.unwrap_or_else(|e| e)
    })
}

/// The registered class of a Python class.
pub(crate) fn class_handle(cls: &Bound<'_, PyType>) -> PyResult<OpaqueClass> {
    let h = opaque_handle(cls)?;
    Ok(h.cast::<PyOpaqueClass>()?.get().class().clone())
}

/// A Python value as a method argument or result.
pub(crate) fn to_qarg(obj: &Bound<'_, PyAny>) -> PyResult<QArg> {
    let py = obj.py();
    if obj.is_none() {
        return Ok(QArg::None);
    }
    if obj.is_instance_of::<PyBool>() {
        return Ok(QArg::Bool(obj.is_truthy()?));
    }
    if let Ok(t) = obj.cast::<PyType>() {
        let basic = py.import("sympy_bela.core.basic")?.getattr("Basic")?;
        if t.is_subclass(&basic)? {
            return Ok(QArg::Class(class_handle(t)?));
        }
        return opaque_qarg(obj);
    }
    if let Ok(s) = obj.cast::<PyString>() {
        return Ok(QArg::Str(s.to_str()?.to_string()));
    }
    if obj.is_exact_instance_of::<pyo3::types::PyFloat>() {
        return Ok(QArg::Float(obj.extract()?));
    }
    if obj.is_instance_of::<PyInt>()
        && let Ok(i) = obj.extract::<i64>()
    {
        return Ok(QArg::Int(i));
    }
    if obj.is_instance_of::<PyList>() || obj.is_instance_of::<PyTuple>() {
        let mut v = vec![];
        for x in obj.try_iter()? {
            v.push(to_qarg(&x?)?);
        }
        return Ok(QArg::List(v));
    }
    if obj.is_instance_of::<PySet>() || obj.is_instance_of::<PyFrozenSet>() {
        let mut v = vec![];
        for x in obj.try_iter()? {
            v.push(to_qarg(&x?)?);
        }
        return Ok(QArg::Set(v));
    }
    match convert(obj)? {
        Some(e) => Ok(QArg::Expr(e)),
        // A mutable matrix: as the immutable one.
        None if obj.has_attr("as_immutable")? => {
            match convert(&obj.call_method0("as_immutable")?)? {
                Some(e) => Ok(QArg::Expr(e)),
                None => opaque_qarg(obj),
            }
        }
        None => opaque_qarg(obj),
    }
}

fn opaque_qarg(obj: &Bound<'_, PyAny>) -> PyResult<QArg> {
    Ok(QArg::Foreign(q::QForeign(std::sync::Arc::new(
        crate::native::to_value(obj)?,
    ))))
}

/// Register the class of `hbar` (built from the core as a constant).
#[pyfunction]
fn _q_hbar(cls: &Bound<'_, PyType>) -> PyResult<()> {
    q::register_builtin(QRole::HBar, &class_handle(cls)?);
    Ok(())
}

/// A method argument as a Python value.
fn from_qarg<'py>(py: Python<'py>, a: &QArg) -> PyResult<Bound<'py, PyAny>> {
    Ok(match a {
        QArg::None | QArg::Object(_) => py.None().into_bound(py),
        QArg::Float(x) => x.into_pyobject(py)?.into_any(),
        QArg::Foreign(value) => {
            let value = value
                .0
                .downcast_ref::<bela_native::Value>()
                .ok_or_else(|| PyTypeError::new_err("unknown quantum argument encoding"))?;
            crate::native::value_to_py(py, value.clone(), None)?
        }
        QArg::Expr(e) => Out(e.clone()).into_pyobject(py)?,
        QArg::Class(c) => match py_class(py, c) {
            Some(t) => t.into_any(),
            None => py.None().into_bound(py),
        },
        QArg::Str(s) => PyString::new(py, s).into_any(),
        QArg::Int(i) => i.into_pyobject(py)?.into_any(),
        QArg::Bool(b) => PyBool::new(py, *b).to_owned().into_any(),
        QArg::List(v) => {
            let items = v
                .iter()
                .map(|x| from_qarg(py, x))
                .collect::<PyResult<Vec<_>>>()?;
            PyTuple::new(py, items)?.into_any()
        }
        QArg::Set(v) => {
            let items = v
                .iter()
                .map(|x| from_qarg(py, x))
                .collect::<PyResult<Vec<_>>>()?;
            PySet::new(py, items)?.into_any()
        }
    })
}

/// The options as a Python dict.
fn opts_dict<'py>(py: Python<'py>, opts: &Opts) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, v) in opts {
        d.set_item(k, from_qarg(py, v)?)?;
    }
    Ok(d)
}

/// Python keyword arguments as options.
fn py_error(py: Python<'_>, e: PyErr) -> Error {
    if e.is_instance_of::<PyNotImplementedError>(py) {
        let msg = e.value(py).str().map(|s| s.to_string()).unwrap_or_default();
        return Error::NotImplemented(msg);
    }
    Error::Foreign(bela_core::foreign::ForeignError::new(
        crate::foreign_errors::PythonException::new(e),
    ))
}

struct Host;

impl QuantumHost for Host {
    fn call(
        &self,
        recv: &QArg,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> bela_core::Result<QArg> {
        crate::host_attach(|py| {
            let r = (|| -> PyResult<QArg> {
                let obj = from_qarg(py, recv)?;
                let a = args
                    .iter()
                    .map(|x| from_qarg(py, x))
                    .collect::<PyResult<Vec<_>>>()?;
                let kw = opts_dict(py, opts)?;
                let r = obj.getattr(name)?.call(PyTuple::new(py, a)?, Some(&kw))?;
                // An ImmutableMatrix (a mutable one isn't an expression).
                if let Ok(m) = r.cast::<crate::PyExpr>() {
                    q::represent::note_immutable(&m.get().inner);
                }
                to_qarg(&r)
            })();
            r.map_err(|e| py_error(py, e))
        })
    }

    fn construct(&self, class: &OpaqueClass, args: &[Expr]) -> bela_core::Result<Expr> {
        crate::host_attach(|py| {
            let r = (|| -> PyResult<Expr> {
                let cls = py_class(py, class)
                    .ok_or_else(|| PyTypeError::new_err("not a Python class"))?;
                let a = PyTuple::new(py, args.iter().map(|x| Out(x.clone())))?;
                require(&cls.call1(a)?)
            })();
            r.map_err(|e| py_error(py, e))
        })
    }

    fn getattr(&self, recv: &QArg, name: &str) -> bela_core::Result<QArg> {
        crate::host_attach(|py| {
            let r = (|| -> PyResult<QArg> { to_qarg(&from_qarg(py, recv)?.getattr(name)?) })();
            r.map_err(|e| py_error(py, e))
        })
    }
}

/// Register a quantum class: the built-in classes of its MRO (classes of
/// `sympy_bela.physics.quantum` with a `_q_role` of their own) and the methods
/// its other classes define.
#[pyfunction]
fn _q_register(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    q::install_host(Box::new(Host));
    let handle = class_handle(cls)?;
    let mut roles = vec![];
    let mut user = vec![];
    let mut builtin = None;
    let _ = py;
    for klass in cls.getattr("__mro__")?.try_iter()? {
        let klass = klass?;
        let dict = klass.getattr("__dict__")?;
        // bela's classes name their built-in class (`_q_role`); a user's
        // subclass of one inherits the attribute.
        let own = dict.contains("_q_role")?;
        if own {
            {
                let r = dict.get_item("_q_role")?;
                let name: String = r.extract()?;
                let role = QRole::from_name(&name)
                    .ok_or_else(|| PyTypeError::new_err(format!("unknown quantum class {name}")))?;
                if klass.is(cls) {
                    builtin = Some(role);
                }
                if !roles.contains(&role) {
                    roles.push(role);
                }
            }
        } else if klass.has_attr("_q_role")? {
            for k in dict.try_iter()? {
                let k: String = k?.extract()?;
                if !k.starts_with("__") || k == "__new__" {
                    user.push(k);
                }
            }
        }
    }
    if roles.is_empty() {
        return Err(PyTypeError::new_err("not a quantum class"));
    }
    q::register_class(&handle, roles, user);
    if let Some(r) = builtin {
        q::register_builtin(r, &handle);
    }
    Ok(())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_q_register, m)?)?;
    m.add_function(wrap_pyfunction!(_q_hbar, m)?)?;
    Ok(())
}

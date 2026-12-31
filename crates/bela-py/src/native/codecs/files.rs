//! Python's objects as what a Bela file holds (`to_bytes`), and back
//! (`from_bytes`). Only here is known which list, dict, set, or mutable
//! matrix is the same object as another. No attribute, method, or class of
//! the caller is used: containers and matrices must have exactly these types.

use std::collections::HashMap;
use std::sync::Arc;

use bela_core::raw::FunctionRef;
use bela_native::Value as Native;
use bela_native::ops::files::{self, Given};
use bela_native::payload::{Attempt, CapabilityRequest};
use bela_serialization::{CONTAINERS, Shared, Value};
use pyo3::exceptions::{PyException, PyMemoryError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{
    PyBool, PyComplex, PyDict, PyFloat, PyFrozenSet, PyInt, PyList, PySet, PyString, PyTuple,
};

use crate::matrices::rep::DenseRep;

/// Steps of the path to an object that a message shows.
const STEPS: usize = 12;

pub(crate) fn capability_into(
    host: &super::super::PyHost<'_>,
    source: &Native,
    request: &CapabilityRequest<'_>,
    output: &mut dyn std::any::Any,
) -> bela_native::Result<Attempt<()>> {
    let py = host.python();
    if std::ptr::eq(request.spec, &files::TAKE) {
        let object = super::super::convert::foreign(py, source).expect("a borrowed object");
        let output = output
            .downcast_mut::<Option<Value>>()
            .expect("the output of files.take");
        *output = Some(take(&object).map_err(super::super::host::py_err)?);
    } else if std::ptr::eq(request.spec, &files::GIVE) {
        let given = output
            .downcast_mut::<Given>()
            .expect("the output of files.give");
        let object = Giver::default()
            .object(py, &given.stored)
            .map_err(|error| super::super::host::py_err(as_bad_file(py, error)))?;
        given.object = super::super::free_groups::raw(object);
    } else {
        return Ok(Attempt::Declined);
    }
    Ok(Attempt::Handled(()))
}

/// Python can fail to hash or compare what is in a set, such as something
/// very deep. The caller gets one kind of error for a file that can't be read.
fn as_bad_file(py: Python<'_>, error: PyErr) -> PyErr {
    if error.is_instance_of::<PyValueError>(py)
        || error.is_instance_of::<PyMemoryError>(py)
        || !error.is_instance_of::<PyException>(py)
    {
        return error;
    }
    let bad = PyValueError::new_err(format!(
        "the file holds a value that can't be made: {error}"
    ));
    bad.set_cause(py, Some(error));
    bad
}

fn take(object: &Bound<'_, PyAny>) -> PyResult<Value> {
    let mut taker = Taker {
        matrices: [
            ("sympy_bela.matrices.dense", "MutableDenseMatrix"),
            ("sympy_bela.matrices.sparse", "MutableSparseMatrix"),
        ],
        done: HashMap::new(),
        path: Vec::new(),
    };
    taker.value(object)
}

struct Taker {
    matrices: [(&'static str, &'static str); 2],
    /// The containers and matrices so far, by address, and `None` for those
    /// that are being read. All of them live as long as the caller's object.
    done: HashMap<usize, Option<Value>>,
    path: Vec<String>,
}

impl Taker {
    fn refuse<T>(&self, what: impl std::fmt::Display) -> PyResult<T> {
        let mut place = self.path[..self.path.len().min(STEPS)].concat();
        if self.path.len() > STEPS {
            place += "...";
        }
        Err(PyTypeError::new_err(if place.is_empty() {
            format!("cannot store {what}")
        } else {
            format!("cannot store {what} (at {place})")
        }))
    }

    fn value(&mut self, o: &Bound<'_, PyAny>) -> PyResult<Value> {
        if let Some(value) = scalar(o)? {
            // An instance of a user's class would come back as one of ours.
            if let Value::Expr(e) = &value
                && o.cast::<crate::PyExpr>().is_ok()
            {
                let ours = crate::Out(e.clone()).into_pyobject(o.py())?;
                if !ours.get_type().is(o.get_type()) {
                    let name = o.get_type().name()?;
                    return self.refuse(format!("an object of type {name}"));
                }
            }
            return Ok(value);
        }
        let address = o.as_ptr() as usize;
        match self.done.get(&address) {
            Some(Some(value)) => return Ok(value.clone()),
            Some(None) => return self.refuse("a container that contains itself"),
            None => {}
        }
        if self.path.len() > CONTAINERS {
            return Err(PyValueError::new_err(format!(
                "a file cannot hold more than {CONTAINERS} containers inside each other"
            )));
        }
        self.done.insert(address, None);
        let value = bela_core::recursion::with_stack(|| self.object(o))?;
        self.done.insert(address, Some(value.clone()));
        Ok(value)
    }

    fn items<'py>(
        &mut self,
        items: impl Iterator<Item = Bound<'py, PyAny>>,
    ) -> PyResult<Shared<Value>> {
        items
            .enumerate()
            .map(|(i, item)| self.item(format!("[{i}]"), &item))
            .collect()
    }

    fn item(&mut self, step: String, item: &Bound<'_, PyAny>) -> PyResult<Value> {
        self.path.push(step);
        let value = self.value(item)?;
        self.path.pop();
        Ok(value)
    }

    fn object(&mut self, o: &Bound<'_, PyAny>) -> PyResult<Value> {
        if let Ok(items) = o.cast_exact::<PyTuple>() {
            return Ok(Value::Tuple(self.items(items.iter())?));
        }
        if let Ok(items) = o.cast_exact::<PyList>() {
            return Ok(Value::List(self.items(items.iter())?));
        }
        if let Ok(items) = o.cast_exact::<PySet>() {
            return Ok(Value::Set(self.items(items.iter())?));
        }
        if let Ok(items) = o.cast_exact::<PyFrozenSet>() {
            return Ok(Value::FrozenSet(self.items(items.iter())?));
        }
        if let Ok(items) = o.cast_exact::<PyDict>() {
            let mut pairs = Vec::with_capacity(items.len());
            for (i, (key, item)) in items.iter().enumerate() {
                let step = match key.cast_exact::<PyString>() {
                    Ok(key) => format!("[{:?}]", key.to_string_lossy()),
                    Err(_) => format!(".values()[{i}]"),
                };
                let key = self.item(format!(".keys()[{i}]"), &key)?;
                pairs.push((key, self.item(step, &item)?));
            }
            return Ok(Value::Dict(pairs.into()));
        }
        if let Some(matrix) = self.matrix(o)? {
            return Ok(matrix);
        }
        if let Some(function) = crate::core::sympify::function_class::function_ref(o)? {
            return match function {
                FunctionRef::Head(head) => Ok(Value::Function(head)),
                FunctionRef::Builtin(f) => self.refuse(format!(
                    "the function {} itself, only what it is applied to",
                    f.name()
                )),
            };
        }
        let class = o.get_type();
        let name = class.name()?;
        if class.is_instance_of::<pyo3::types::PyType>()
            && o.is_instance_of::<pyo3::types::PyType>()
        {
            let name = o.getattr("__name__")?;
            return self.refuse(format!("the class {name}"));
        }
        self.refuse(format!("an object of type {name}"))
    }

    fn matrix(&self, o: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
        let py = o.py();
        for (sparse, (module, class)) in [false, true].into_iter().zip(self.matrices) {
            if !o.get_type().is(&py.import(module)?.getattr(class)?) {
                continue;
            }
            let storage = o.getattr(pyo3::intern!(py, "_storage"))?;
            let storage = storage.cast::<DenseRep>()?.borrow();
            let storage = storage.state()?;
            let matrix = files::stored_matrix(&storage.matrix, sparse);
            return Ok(Some(Value::Matrix(Arc::new(matrix))));
        }
        Ok(None)
    }
}

/// What has no parts, or is an expression.
fn scalar(o: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
    if let Ok(e) = o.cast::<crate::PyExpr>() {
        return Ok(Some(Value::Expr(crate::operand(e))));
    }
    if let Ok(e) = o.cast_exact::<crate::bindings::expression::Expression>() {
        return scalar(&e.get().dialect_view(o.py())?);
    }
    Ok(Some(if o.is_none() {
        Value::None
    } else if let Ok(b) = o.cast_exact::<PyBool>() {
        Value::Bool(b.is_true())
    } else if o.is_exact_instance_of::<PyInt>() {
        Value::Int(crate::core::bigint_from_py(o)?)
    } else if let Ok(x) = o.cast_exact::<PyFloat>() {
        Value::Float(x.value().to_bits())
    } else if let Ok(z) = o.cast_exact::<PyComplex>() {
        Value::Complex(z.real().to_bits(), z.imag().to_bits())
    } else if let Ok(s) = o.cast_exact::<PyString>() {
        // A lone surrogate is a ValueError here.
        Value::Str(s.to_cow()?.as_ref().into())
    } else {
        return Ok(None);
    }))
}

/// Makes the objects. Each `Shared` and `Arc` becomes one object.
#[derive(Default)]
struct Giver<'py> {
    done: HashMap<usize, Bound<'py, PyAny>>,
}

impl<'py> Giver<'py> {
    fn object(&mut self, py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
        let address = match value {
            Value::Expr(e) => return crate::Out(e.clone()).into_pyobject(py),
            Value::Function(head) => {
                return crate::wrappers::function_class(py, &FunctionRef::Head(head.clone()));
            }
            Value::None => return Ok(py.None().into_bound(py)),
            Value::Bool(b) => return Ok(PyBool::new(py, *b).to_owned().into_any()),
            Value::Int(n) => return crate::integer_to_py(py, &n.clone().into()),
            Value::Float(bits) => return Ok(PyFloat::new(py, f64::from_bits(*bits)).into_any()),
            Value::Complex(re, im) => {
                let (re, im) = (f64::from_bits(*re), f64::from_bits(*im));
                return Ok(PyComplex::from_doubles(py, re, im).into_any());
            }
            Value::Str(s) => return Ok(PyString::new(py, s).into_any()),
            Value::Matrix(m) => Arc::as_ptr(m) as usize,
            Value::Dict(items) => items.address(),
            Value::Tuple(items)
            | Value::List(items)
            | Value::Set(items)
            | Value::FrozenSet(items) => items.address(),
        };
        if let Some(object) = self.done.get(&address) {
            return Ok(object.clone());
        }
        let object = bela_core::recursion::with_stack(|| self.container(py, value))?;
        self.done.insert(address, object.clone());
        Ok(object)
    }

    fn container(&mut self, py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
        let mut all = |items: &[Value]| -> PyResult<Vec<Bound<'py, PyAny>>> {
            items.iter().map(|item| self.object(py, item)).collect()
        };
        // Python's equality decides at last whether two keys are different.
        let different = |count: usize, items: usize| match count == items {
            true => Ok(()),
            false => Err(PyValueError::new_err(
                "the file is damaged: a dict or set has two equal keys",
            )),
        };
        Ok(match value {
            Value::Tuple(items) => PyTuple::new(py, all(items)?)?.into_any(),
            Value::List(items) => PyList::new(py, all(items)?)?.into_any(),
            Value::Set(items) => {
                let set = PySet::new(py, all(items)?)?;
                different(set.len(), items.len())?;
                set.into_any()
            }
            Value::FrozenSet(items) => {
                let set = PyFrozenSet::new(py, all(items)?)?;
                different(set.len(), items.len())?;
                set.into_any()
            }
            Value::Dict(items) => {
                let dict = PyDict::new(py);
                for (key, item) in items.iter() {
                    dict.set_item(self.object(py, key)?, self.object(py, item)?)?;
                }
                different(dict.len(), items.len())?;
                dict.into_any()
            }
            Value::Matrix(matrix) => {
                let (matrix, sparse) = files::whole_matrix(bela_core::Context::global(), matrix);
                let (module, class) = match sparse {
                    true => ("sympy_bela.matrices.sparse", "MutableSparseMatrix"),
                    false => ("sympy_bela.matrices.dense", "MutableDenseMatrix"),
                };
                py.import(module)?
                    .getattr(class)?
                    .call_method1("_fromrs", (crate::matrices::dense::out(matrix),))?
            }
            _ => unreachable!("no container"),
        })
    }
}

//! The native `Function` type and `Unknown`: Python views of engine values
//! (`bela_native::function_value`, `bela_native::unknown`). Declaration,
//! calling, `with_options` with its fixed-option check, `derivative`, `plot` and
//! `domain` are engine logic reached through the shared operation table, as
//! from C; this is call glue only.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_native::ops::structure::head;
use bela_native::{OPS, Op, Value, function_value};

use super::codecs::head::Head;

/// Every function is a `Head` (`isinstance(sin, Head)`).
#[pyclass(frozen, extends = Head, module = "sympy_bela", name = "Function")]
pub(crate) struct NativeFunction(Value);

/// A `Function` object for an engine function value.
fn init(v: Value) -> PyClassInitializer<NativeFunction> {
    PyClassInitializer::from(Head(None)).add_subclass(NativeFunction(v))
}

/// The view of the engine's `Unknown` value.
#[pyclass(frozen, module = "sympy_bela", name = "Unknown")]
pub(crate) struct NativeUnknown(Value);

fn op(name: &str) -> PyResult<&'static Op> {
    Ok(OPS[super::index_of(name)?])
}

/// The single base `Function` of each operation, so pickling restores it
/// by identity.
fn base(py: Python<'_>, name: &str) -> PyResult<Py<NativeFunction>> {
    static MADE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    let made = MADE.get_or_init(py, || PyDict::new(py).unbind()).bind(py);
    if let Some(f) = made.get_item(name)? {
        return Ok(f.cast_into::<NativeFunction>()?.unbind());
    }
    let f = Py::new(py, init(function_value::operation(op(name)?)))?;
    made.set_item(name, &f)?;
    Ok(f)
}

/// `_native_math_function("native.ln")`: the `Function` of an operation.
#[pyfunction]
fn _native_math_function(py: Python<'_>, name: &str) -> PyResult<Py<NativeFunction>> {
    base(py, name)
}

/// The native view of an engine `Function` or `Unknown` value; `None` for
/// any other value.
pub(super) fn view<'py>(py: Python<'py>, v: &Value) -> PyResult<Option<Bound<'py, PyAny>>> {
    if function_value::is_function(v) {
        return Ok(Some(Bound::new(py, init(v.clone()))?.into_any()));
    }
    if bela_native::unknown::is_unknown(v) {
        return Ok(Some(Bound::new(py, NativeUnknown(v.clone()))?.into_any()));
    }
    Ok(None)
}

/// The engine value a native `Function` or `Unknown` view shows.
pub(super) fn value(obj: &Bound<'_, PyAny>) -> Option<Value> {
    if let Ok(f) = obj.cast::<NativeFunction>() {
        return Some(f.get().0.clone());
    }
    obj.cast::<NativeUnknown>().ok().map(|u| u.get().0.clone())
}

/// Python arguments as engine values, converted for `op`'s parameters.
fn values<'py>(
    op: &'static Op,
    args: impl Iterator<Item = Bound<'py, PyAny>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<(Vec<Value>, Vec<(String, Value)>)> {
    let positional = args
        .map(|x| super::convert::argument(op, &x))
        .collect::<PyResult<Vec<_>>>()?;
    let mut keywords = Vec::new();
    for (key, value) in kwargs.into_iter().flat_map(|kw| kw.iter()) {
        keywords.push((
            key.extract::<String>()?,
            super::convert::argument(op, &value)?,
        ));
    }
    Ok((positional, keywords))
}

/// Run the table operation `name` with `receiver` first and the given
/// engine arguments, as the native view.
fn run<'py>(
    py: Python<'py>,
    name: &str,
    receiver: Value,
    (mut positional, keywords): (Vec<Value>, Vec<(String, Value)>),
) -> PyResult<Bound<'py, PyAny>> {
    let op = op(name)?;
    positional.insert(0, receiver);
    let args = bela_native::bind(op, positional, keywords).map_err(|e| super::error(py, e))?;
    let result = super::run_value(py, op, &args, None)?;
    super::convert::to_native_view(py, result)
}

impl NativeFunction {
    /// The operation whose parameters convert this function's call
    /// arguments: its own for a built-in, the declaration's otherwise.
    fn argument_op(&self) -> PyResult<&'static Op> {
        match function_value::as_operation(&self.0) {
            Some((op, _)) => Ok(op),
            None => op("native.Function"),
        }
    }

    fn name(&self, py: Python<'_>) -> PyResult<String> {
        super::with_ctx(py, |c| function_value::name(c, &self.0))
    }

    /// This function as a head's engine value: its function value, or for
    /// an operation without fixed arguments (`maximum`) the head of what it
    /// builds from two fresh symbols.
    pub(super) fn head_value(&self, py: Python<'_>) -> PyResult<Value> {
        if let Some(f) = super::with_ctx(py, |c| {
            Ok(function_value::reference(c, &self.0).ok().flatten())
        })? {
            return Ok(Value::Function(f));
        }
        let Some((op, options)) = function_value::as_operation(&self.0) else {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "this function has no head",
            ));
        };
        let built = super::with_ctx(py, |c| {
            let probes = (0..2)
                .map(|_| Value::Expr(c.core.new_dummy(None, &[])))
                .collect();
            let keywords = options
                .iter()
                .map(|(k, v)| (k.as_ref(), v.clone()))
                .collect();
            bela_native::bind::run_op(c, op, probes, keywords)
        });
        match built {
            Ok(Value::Expr(e))
                if matches!(
                    e.node(),
                    bela_core::Node::Func(..) | bela_core::Node::Apply(..)
                ) =>
            {
                Ok(head::Head::value(&e))
            }
            _ => Err(pyo3::exceptions::PyTypeError::new_err(
                "this function has no head",
            )),
        }
    }
}

#[pymethods]
impl NativeFunction {
    /// `Function(name, *, domain=, codomain=, regularity=, ...)`: declare an
    /// unknown function (the `native.Function` operation).
    #[new]
    #[pyo3(signature = (*args, **kwargs))]
    fn new(
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let op = op("native.Function")?;
        let (positional, keywords) = values(op, args.iter(), kwargs)?;
        let args = bela_native::bind_named(op, "Function", positional, keywords)
            .map_err(|e| super::error(py, e))?;
        match super::run_value(py, op, &args, None)? {
            f if function_value::is_function(&f) => Ok(init(f)),
            _ => Err(pyo3::exceptions::PyTypeError::new_err(
                "Function(): the declaration did not return a function",
            )),
        }
    }

    /// `Function.from_formula(lambda t: t**2)`: the function `t ↦ t**2`.
    #[staticmethod]
    #[pyo3(signature = (*args, **kwargs), text_signature = "(formula)")]
    fn from_formula<'py>(
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let op = op("native.Function.from_formula")?;
        let (positional, keywords) = values(op, args.iter(), kwargs)?;
        let args = bela_native::bind(op, positional, keywords).map_err(|e| super::error(py, e))?;
        let result = super::run_value(py, op, &args, None)?;
        super::convert::to_native_view(py, result)
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let arguments = values(self.argument_op()?, args.iter(), kwargs)?;
        run(py, "native.Function.__call__", self.0.clone(), arguments)
    }

    /// A `Function` with these keyword options fixed
    /// (`heaviside.with_options(at_zero=1/2)`); calling `with_options`
    /// again replaces an option.
    #[pyo3(signature = (**options))]
    fn with_options<'py>(
        &self,
        py: Python<'py>,
        options: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let empty = PyTuple::empty(py);
        let arguments = values(self.argument_op()?, empty.iter(), options)?;
        run(
            py,
            "native.Function.with_options",
            self.0.clone(),
            arguments,
        )
    }

    /// `f.derivative()`: the derivative as a `Function`; `at=` its value at
    /// a point, `order=` one order per argument for several arguments.
    #[pyo3(
        signature = (*args, **kwargs),
        text_signature = "(self, *, order=None, at=None)"
    )]
    fn derivative<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let arguments = values(op("native.Function.derivative")?, args.iter(), kwargs)?;
        run(py, "native.Function.derivative", self.0.clone(), arguments)
    }

    /// `sin.plot(over=(0, 2*pi))`: the function of one argument plotted, as
    /// `sin(x).plot(x, over=..., label="sin")`.
    #[pyo3(
        signature = (*args, **kwargs),
        text_signature = "(self, *, over=None, label=None, kind=None, samples=None)"
    )]
    fn plot<'py>(
        &self,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = args.py();
        let arguments = values(op("native.Function.plot")?, args.iter(), kwargs)?;
        let data = run(py, "native.Function.plot", self.0.clone(), arguments)?;
        let fields = data.cast_into::<PyDict>()?;
        py.import("sympy_bela._plot")?
            .getattr("Plot")?
            .call((), Some(&fields))
    }

    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let Ok(other) = other.cast::<NativeFunction>() else {
            // An engine head (`sin(x).head == sin`).
            if let Ok(h) = other.cast_exact::<Head>() {
                let that = Head::value(&h)?;
                let Ok(this) = self.head_value(py) else {
                    return Ok(false);
                };
                return super::with_ctx(py, |c| {
                    Ok(
                        match (head::template_of(c, &this), head::template_of(c, &that)) {
                            (Some(a), Some(b)) => head::same(&a, &b),
                            _ => false,
                        },
                    )
                });
            }
            return Ok(false);
        };
        let other = other.get().0.clone();
        super::with_ctx(py, |c| function_value::equal(c, &self.0, &other))
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        use std::hash::{Hash, Hasher};
        // Equal to its head's hash when it is a head (`sin == sin(x).head`).
        if let Ok(value) = self.head_value(py)
            && let Some(t) = super::with_ctx(py, |c| Ok(head::template_of(c, &value)))?
        {
            return Ok(head::hash(&t) as isize);
        }
        let reference = super::with_ctx(py, |c| Ok(function_value::reference(c, &self.0).ok()))?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match reference.flatten() {
            Some(f) => f.hash(&mut h),
            None => self.name(py)?.hash(&mut h),
        }
        Ok(h.finish() as isize)
    }

    #[getter]
    fn __name__(&self, py: Python<'_>) -> PyResult<String> {
        self.name(py)
    }

    #[getter]
    fn __doc__(&self) -> Option<&'static str> {
        function_value::as_operation(&self.0).and_then(|(op, _)| op.documentation(|_| None))
    }

    fn __getattr__(&self, name: &str) -> PyResult<Py<PyAny>> {
        Err(super::missing_attribute("Function", "function", name))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        match function_value::as_operation(&self.0) {
            Some(_) => self.0.py_repr().map_err(|e| super::error(py, e)),
            None => self.name(py),
        }
    }

    fn __reduce__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let Some((op, options)) = function_value::as_operation(&self.0) else {
            return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                "cannot pickle the function {}",
                self.name(py)?
            )));
        };
        let maker = py
            .import("sympy_bela._sympy_bela")?
            .getattr("_native_math_function")?;
        if options.is_empty() {
            return (maker, (op.name,)).into_pyobject(py).map(Bound::into_any);
        }
        let kw = PyDict::new(py);
        for (key, value) in options {
            kw.set_item(key, super::convert::to_native_view(py, value.clone())?)?;
        }
        let call = py
            .import("operator")?
            .getattr("methodcaller")?
            .call(("with_options",), Some(&kw))?;
        let restored = base(py, op.name)?;
        (call, (restored,)).into_pyobject(py).map(Bound::into_any)
    }
}

#[pymethods]
impl NativeUnknown {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_repr().map_err(|e| super::error(py, e))
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        super::with_ctx(py, |c| c.truthy(&self.0))
    }
}

/// `__signature__`: on the class, the declaration operation's signature
/// (`Function(name, *, domain=None, ...)`); on a built-in, its operation's,
/// with fixed options as their defaults.
#[pyclass(frozen, module = "sympy_bela")]
struct FunctionSignature;

#[pymethods]
impl FunctionSignature {
    fn __get__<'py>(
        &self,
        instance: Option<&Bound<'py, PyAny>>,
        owner: Option<&Bound<'py, PyType>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = match (instance, owner) {
            (Some(i), _) => i.py(),
            (None, Some(o)) => o.py(),
            (None, None) => {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "__get__(None, None) is invalid",
                ));
            }
        };
        let Some(instance) = instance.filter(|i| !i.is_none()) else {
            return super::signature(py, op("native.Function")?);
        };
        let f = instance.cast::<NativeFunction>()?.get();
        let Some((op, options)) = function_value::as_operation(&f.0) else {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "no signature found for {}",
                f.name(py)?
            )));
        };
        let signature = super::signature(py, op)?;
        if options.is_empty() {
            return Ok(signature);
        }
        let mut parameters = Vec::new();
        for p in signature
            .getattr("parameters")?
            .call_method0("values")?
            .try_iter()?
        {
            let p = p?;
            let name: String = p.getattr("name")?.extract()?;
            match options.iter().find(|(key, _)| *key == name) {
                Some((_, value)) => {
                    let kw = PyDict::new(py);
                    kw.set_item(
                        "default",
                        super::convert::to_native_view(py, value.clone())?,
                    )?;
                    parameters.push(p.call_method("replace", (), Some(&kw))?);
                }
                None => parameters.push(p),
            }
        }
        let kw = PyDict::new(py);
        kw.set_item("parameters", parameters)?;
        signature.call_method("replace", (), Some(&kw))
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let cls = py.get_type::<NativeFunction>();
    cls.setattr("__signature__", Bound::new(py, FunctionSignature)?)?;
    cls.setattr(
        "transform",
        Bound::new(
            py,
            super::polynomial::PolynomialMethod::unbound(op("Function.transform")?),
        )?,
    )?;
    m.add("_NativeFunction", &cls)?;
    m.add("_NativeUnknown", py.get_type::<NativeUnknown>())?;
    m.add("Head", py.get_type::<Head>())?;
    super::codecs::pattern_match::register(py)?;
    m.add_function(wrap_pyfunction!(_native_math_function, m)?)
}

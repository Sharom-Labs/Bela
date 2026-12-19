//! `inspect.signature` of bela's classes, as SymPy's.
//!
//! `inspect` skips a native (`builtin_function_or_method`) `__new__` and
//! would report `()` for every class constructed in Rust. The class
//! attribute `__signature__` (a [`ClassSignature`] on `Base` and on the
//! other natively constructed classes) gives `inspect` the signature
//! SymPy shows instead:
//!
//! - a built-in function class (or other class whose SymPy signature
//!   comes from its `eval`): SymPy's, from [`table`];
//! - another `FunctionClass` (`Function`, user subclasses, `Function("f")`):
//!   `inspect.signature(cls.eval)`, SymPy's own rule;
//! - else the native `__new__`'s text signature without its `cls`, when
//!   the nearest constructor is native; a Python `__new__`/`__init__` is
//!   left to `inspect`.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyCFunction, PyDict, PyFunction, PyList, PyTuple, PyType};

use crate::attr::AttrExt as _;

use crate::core::classes;
use crate::core::sympify::sympify_value;

mod table;

/// The descriptor behind `cls.__signature__`: the class's call signature
/// (None on an instance, so `inspect` then reads the instance as usual).
#[pyclass(frozen, module = "sympy_bela._sympy_bela", name = "_ClassSignature")]
pub(crate) struct ClassSignature;

#[pymethods]
impl ClassSignature {
    #[new]
    fn new() -> Self {
        ClassSignature
    }

    fn __get__<'py>(
        &self,
        obj: Option<&Bound<'py, PyAny>>,
        owner: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        match (obj, owner) {
            (None, Some(cls)) => class_signature(cls),
            _ => Ok(None),
        }
    }
}

/// `cls`'s signature as SymPy's `inspect.signature` shows it, or None to
/// let `inspect` work it out.
fn class_signature<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = cls.py();
    let Ok(cls) = cls.cast::<PyType>() else {
        return Ok(None);
    };
    if let Some(text) = table::lookup(&home(cls)?) {
        static SIGNATURES: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
        let cache = SIGNATURES
            .get_or_init(py, || PyDict::new(py).unbind())
            .bind(py);
        if let Some(signature) = cache.get_item(text)? {
            return Ok(Some(signature));
        }
        let signature = from_text(py, text)?;
        cache.set_item(text, &signature)?;
        return Ok(Some(signature));
    }
    let inspect = py.import("inspect")?;
    if cls.is_instance(&classes::function_class(py)?)?
        && let Ok(eval) = cls.getattr("eval")
    {
        return eval_signature(&inspect, &eval).map(Some);
    }
    let object = py.import("builtins")?.getattr("object")?;
    for base in cls.getattr("__mro__")?.cast::<PyTuple>()?.iter() {
        if base.is(&object) {
            break;
        }
        let dict = base.getattr("__dict__")?;
        if let Ok(new) = dict.get_item("__new__") {
            if !new.is_instance_of::<PyCFunction>() {
                return Ok(None);
            }
            // A native constructor's text signature is immutable. Reuse its
            // parsed, cls-less signature, but never retain a user class or a
            // bound method through this cache (singleton classes must collect).
            static NATIVE: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
            let cache = NATIVE.get_or_init(py, || PyDict::new(py).unbind()).bind(py);
            let cacheable = new.getattr("__self__")?.is_instance_of::<PyModule>()
                && new
                    .getattr("__module__")?
                    .extract::<String>()?
                    .starts_with("sympy_bela.");
            if cacheable && let Some(signature) = cache.get_item(&new)? {
                return Ok(Some(signature));
            }
            let Ok(sig) = inspect.getattr("signature")?.call1((&new,)) else {
                return Ok(None);
            };
            let params = PyList::new(
                py,
                sig.getattr("parameters")?
                    .call_method0("values")?
                    .try_iter()?
                    .collect::<PyResult<Vec<_>>>()?,
            )?;
            let rest = params.get_slice(1.min(params.len()), params.len());
            let kw = PyDict::new(py);
            kw.set_item("parameters", rest)?;
            let signature = sig.call_method("replace", (), Some(&kw))?;
            if cacheable {
                cache.set_item(new, &signature)?;
            }
            return Ok(Some(signature));
        }
        if dict.contains("__init__")? {
            return Ok(None);
        }
    }
    Ok(None)
}

/// An undecorated Python function without defaults or annotations has a
/// signature determined solely by its code and whether it is bound. Cache
/// these immutable signatures by weak code identity, never by bound methods
/// or their classes. Mutable metadata and decorated callables use inspect itself.
fn eval_signature<'py>(
    inspect: &Bound<'py, PyModule>,
    eval: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = eval.py();
    let function = if eval.is_instance_of::<PyFunction>() {
        None
    } else {
        static METHOD: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        let method = METHOD.get_or_try_init(py, || {
            Ok::<_, PyErr>(py.import("types")?.getattr("MethodType")?.unbind())
        })?;
        if !eval.get_type().is(method.bind(py)) {
            return inspect.getattr("signature")?.call1((eval,));
        }
        Some(eval.getattr(pyo3::intern!(py, "__func__"))?)
    };
    let bound = function.is_some();
    let function = function.as_ref().unwrap_or(eval);
    // Do not evaluate annotation thunks before inspect does: they can mutate
    // other function metadata. Nor call a custom annotations dictionary's len.
    if !function.is_instance_of::<PyFunction>()
        || function
            .get_attr_opt("__annotate__")?
            .is_some_and(|hook| !hook.is_none())
    {
        return inspect.getattr("signature")?.call1((eval,));
    }
    let annotations = function.getattr("__annotations__")?;
    if annotations.get_type().is(py.get_type::<PyDict>())
        && annotations.len()? == 0
        && function.getattr("__defaults__")?.is_none()
        && function.getattr("__kwdefaults__")?.is_none()
        && function.get_attr_opt("__signature__")?.is_none()
        && function.get_attr_opt("__wrapped__")?.is_none()
        && function.get_attr_opt("__text_signature__")?.is_none()
    {
        static CACHES: PyOnceLock<Py<PyTuple>> = PyOnceLock::new();
        let caches = CACHES.get_or_try_init(py, || {
            Ok::<_, PyErr>(
                PyTuple::new(
                    py,
                    [
                        PyDict::new(py).into_any(),
                        PyDict::new(py).into_any(),
                        py.import("weakref")?.getattr("ref")?,
                    ],
                )?
                .unbind(),
            )
        })?;
        let caches = caches.bind(py);
        let cache = caches.get_item(usize::from(bound))?.cast_into::<PyDict>()?;
        let code = function.getattr("__code__")?;
        let key = code.as_ptr() as usize;
        // Hashing code can invoke arbitrary __hash__ on manually supplied
        // constants. Use identity instead, verifying its weak reference so
        // pointer reuse cannot return an unrelated signature.
        if let Some(entry) = cache.get_item(key)? {
            let entry = entry.cast::<PyTuple>()?;
            if entry.get_item(0)?.call0()?.is(&code) {
                return entry.get_item(1);
            }
        }
        let signature = inspect.getattr("signature")?.call1((eval,))?;
        // Even if metadata changed while inspect ran, never cache defaults,
        // annotations or custom signature/parameter objects owning Python state.
        let signature_type = inspect.getattr("Signature")?;
        let parameter_type = inspect.getattr("Parameter")?;
        let empty = signature_type.getattr("empty")?;
        if !signature.get_type().is(&signature_type)
            || !signature.getattr("return_annotation")?.is(&empty)
        {
            return Ok(signature);
        }
        for parameter in signature
            .getattr("parameters")?
            .call_method0("values")?
            .try_iter()?
        {
            let parameter = parameter?;
            if !parameter.get_type().is(&parameter_type)
                || !parameter.getattr("default")?.is(&empty)
                || !parameter.getattr("annotation")?.is(&empty)
                || !parameter
                    .getattr("name")?
                    .get_type()
                    .is(py.get_type::<pyo3::types::PyString>())
            {
                return Ok(signature);
            }
        }
        if !function.getattr("__code__")?.is(&code)
            || !function.getattr("__defaults__")?.is_none()
            || !function.getattr("__kwdefaults__")?.is_none()
            || function.get_attr_opt("__signature__")?.is_some()
            || function.get_attr_opt("__wrapped__")?.is_some()
            || function.get_attr_opt("__text_signature__")?.is_some()
        {
            return Ok(signature);
        }
        // Dead-code entries own only parameter strings, not code/classes.
        // Bound their metadata too, rather than accumulating dead identities.
        if cache.len() >= 1024 {
            cache.clear();
        }
        let weak = caches.get_item(2)?.call1((&code,))?;
        cache.set_item(key, PyTuple::new(py, [weak, signature.clone()])?)?;
        return Ok(signature);
    }
    inspect.getattr("signature")?.call1((eval,))
}

/// `module.qualname` without the leading `sympy_bela.`, by the module bela
/// defines `cls` in (not SymPy's name for it); empty outside bela.
fn home(cls: &Bound<'_, PyType>) -> PyResult<String> {
    let module = crate::naming::module_of(cls.as_any())?;
    Ok(match module.strip_prefix("sympy_bela.") {
        Some(m) => format!("{m}.{}", cls.qualname()?),
        None => String::new(),
    })
}

/// An `inspect.Signature` from a parameter list `(a, b=1/2, *args, **kw)`:
/// a default is a Python literal (`None`, `True`, `()`), a singleton of
/// `S` (`UniversalSet`), or else a SymPy number (`sympify` of its text).
fn from_text<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    let inspect = py.import("inspect")?;
    let parameter = inspect.getattr("Parameter")?;
    let inner = text.trim_start_matches('(').trim_end_matches(')');
    let mut kind = parameter.getattr("POSITIONAL_OR_KEYWORD")?;
    let mut params = Vec::new();
    for part in inner.split(", ").filter(|p| !p.is_empty()) {
        let kw = PyDict::new(py);
        let (name, this_kind) = if let Some(n) = part.strip_prefix("**") {
            (n, parameter.getattr("VAR_KEYWORD")?)
        } else if let Some(n) = part.strip_prefix('*') {
            kind = parameter.getattr("KEYWORD_ONLY")?;
            (n, parameter.getattr("VAR_POSITIONAL")?)
        } else if let Some((n, d)) = part.split_once('=') {
            let default = default_value(py, d)?;
            kw.set_item("default", default)?;
            (n, kind.clone())
        } else {
            (part, kind.clone())
        };
        params.push(parameter.call((name, this_kind), Some(&kw))?);
    }
    inspect.getattr("Signature")?.call1((params,))
}

/// The default value spelled `text` in a table signature.
fn default_value<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Ok(v) = py.import("ast")?.getattr("literal_eval")?.call1((text,)) {
        // a number default is SymPy's (`k=S.One`), the others Python's
        let number = (v.is_instance_of::<pyo3::types::PyInt>()
            || v.is_instance_of::<pyo3::types::PyFloat>())
            && !v.is_instance_of::<pyo3::types::PyBool>();
        return if number { sympify_value(&v) } else { Ok(v) };
    }
    if text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        if let Ok(v) = classes::s(py, text) {
            return Ok(v);
        }
    }
    sympify_value(&text.into_pyobject(py)?.into_any())
}

/// Sets `cls.__signature__`, for `cls` and its subclasses.
pub(crate) fn install_on(cls: &Bound<'_, PyAny>) -> PyResult<()> {
    cls.setattr("__signature__", Bound::new(cls.py(), ClassSignature)?)
}

/// Installs `__signature__` on `Base`, the root of the expression classes.
pub(crate) fn install(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ClassSignature>()?;
    install_on(&m.getattr("Base")?)
}

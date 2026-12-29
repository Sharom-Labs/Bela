//! User subclasses of `Basic` and `Expr`: `Basic.__new__`, registering a
//! class with the engine on first use (what it defines decides which hooks
//! the core calls), and the dispatch of those hooks to its methods.

use crate::attr::AttrExt as _;
use bela_core::Expr;
use bela_core::assume::Fact;
use pyo3::exceptions::{PyAttributeError, PyIndexError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyString, PyTuple, PyType};

use super::class_facts::is_fact_property;
use super::{has_own, vars};
use crate::PyExpr;
use crate::core::classes;
use crate::core::numbers::is_sympify_error;
use crate::core::sympify::sympify_strict;
use crate::opaque::{PyOpaqueClass, opaque_class};

/// The `_eval_expand_<hint>` hints a class can define.
const EXPAND_HINTS: [&str; 8] = [
    "basic",
    "complex",
    "log",
    "multinomial",
    "mul",
    "power_base",
    "power_exp",
    "trig",
];

/// The methods behind the other hooks, by hook name.
const METHOD_HOOKS: [(&str, &str); 10] = [
    ("subs", "_eval_subs"),
    ("derivative", "_eval_derivative"),
    ("evalf", "_eval_evalf"),
    ("as_real_imag", "as_real_imag"),
    ("str", "_sympystr"),
    ("repr", "_sympyrepr"),
    ("power", "_eval_power"),
    ("conjugate", "_eval_conjugate"),
    ("adjoint", "_eval_adjoint"),
    ("keyed", "_hashable_content"),
];

/// The packages besides `sympy_bela.core` whose classes are bela's own
/// built-in classes (SymPy's classes outside its core that the engine
/// builds), except the `Function`s evaluated by a Python `eval`.
const BUILTIN_PACKAGES: [&str; 3] = [
    "sympy_bela.functions.",
    "sympy_bela.series.",
    "sympy_bela.concrete.",
];

/// The modules outside `sympy_bela.functions` whose functions are built-in
/// functions (`Function` subclasses that are bela's own): those of
/// `sympy.codegen` and the integral transforms.
const FUNCTION_MODULES: [&str; 6] = [
    "sympy_bela.codegen.cfunctions",
    "sympy_bela.codegen.numpy_nodes",
    "sympy_bela.codegen.scipy_nodes",
    "sympy_bela.codegen.fnodes",
    "sympy_bela.integrals.transforms",
    "sympy_bela.integrals.laplace",
];

/// Whether `cls` is one of bela's own classes: of `sympy_bela.core`, or
/// built in from the function, series and concrete packages (a
/// `Function` there that isn't a `DefinedFunction`, or a
/// `DefinedFunction` marked `_bela_python_eval` because SymPy's class
/// is one, is evaluated by its Python `eval`, as a user's).
#[pyfunction]
#[pyo3(name = "_is_core")]
pub(crate) fn is_core(cls: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = cls.py();
    // Native inherited methods are defaults, not user overrides. Otherwise
    // their callback re-enters the same engine hook and suppresses it.
    if cls.is(py.get_type::<PyExpr>()) {
        return Ok(true);
    }
    // where bela defines it: a class renamed after SymPy's has the
    // `__module__` of SymPy's
    let module = crate::naming::module_of(cls)?;
    let module = module.as_str();
    if module.starts_with("sympy_bela.core.") || FUNCTION_MODULES.contains(&module) {
        return Ok(true);
    }
    if !BUILTIN_PACKAGES.iter().any(|p| module.starts_with(p)) {
        return Ok(false);
    }
    let Ok(cls) = cls.cast::<PyType>() else {
        return Ok(true);
    };
    Ok(!cls.is_subclass(&classes::function(py)?)?
        || (cls.is_subclass(&classes::defined_function(py)?)?
            && !cls.has_attr(pyo3::intern!(py, "_bela_python_eval"))?))
}

/// Whether a class in `cls`'s MRO other than bela's generic bases
/// (`Basic`, `Expr`, ...) defines `name`.
#[pyfunction]
#[pyo3(name = "_defines")]
pub(crate) fn defines(cls: &Bound<'_, PyAny>, name: &str) -> PyResult<bool> {
    let py = cls.py();
    let mro = cls.getattr(pyo3::intern!(py, "__mro__"))?;
    for klass in mro.try_iter()? {
        let klass = klass?;
        if has_own(&klass, name)? {
            // (`NumberSymbol._eval_evalf` serves a user's constant.)
            return Ok(!is_core(&klass)?
                || klass.is(&classes::assoc_op(py)?)
                || klass.is(&classes::lattice_op(py)?)
                || klass.is(&classes::number_symbol(py)?));
        }
    }
    Ok(false)
}

fn subclass(cls: &Bound<'_, PyType>, of: PyResult<Bound<'_, PyAny>>) -> PyResult<bool> {
    cls.is_subclass(&of?)
}

/// `cls.class_key()[:2]` as ints, `(5, 0)` if it isn't.
fn class_key(cls: &Bound<'_, PyType>) -> PyResult<(i64, i64)> {
    let py = cls.py();
    let ints = || -> PyResult<(i64, i64)> {
        let key = cls.call_method0(pyo3::intern!(cls.py(), "class_key"))?;
        let int = py.get_type::<PyInt>();
        Ok((
            int.call1((key.get_item(0)?,))?.extract()?,
            int.call1((key.get_item(1)?,))?.extract()?,
        ))
    };
    match ints() {
        Ok(k) => Ok(k),
        Err(e)
            if e.is_instance_of::<PyTypeError>(py)
                || e.is_instance_of::<PyValueError>(py)
                || e.is_instance_of::<PyIndexError>(py) =>
        {
            Ok((5, 0))
        }
        Err(e) => Err(e),
    }
}

/// Whether `cls`'s metaclass looks attributes up as `type` does: `type`
/// itself, or a metaclass (as `PredicateMeta`, `FunctionClass`) whose own
/// classes define no attribute lookup hooks, no `__mro__` or `__dict__`
/// and no `is_<fact>` attribute (which, as data descriptors, would shadow
/// the class's own).
fn plain_metaclass(cls: &Bound<'_, PyType>) -> PyResult<bool> {
    let py = cls.py();
    let meta = cls.get_type();
    let base = py.get_type::<PyType>();
    if meta.is(&base) {
        return Ok(true);
    }
    let object = py.get_type::<PyAny>();
    for m in meta.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let m = m?;
        if m.is(&base) || m.is(&object) {
            continue;
        }
        for key in vars(&m)?.try_iter()? {
            let key = key?;
            let Ok(key) = key.cast::<PyString>() else {
                return Ok(false);
            };
            let key = key.to_cow()?;
            if key.starts_with("is_")
                || matches!(
                    &*key,
                    "__getattr__" | "__getattribute__" | "__mro__" | "__dict__"
                )
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Register the user class `cls` with the engine, keeping the handle as
/// its `_bela_class`.
#[pyfunction]
#[pyo3(name = "_opaque_register")]
pub(crate) fn opaque_register<'py>(cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let kind = if subclass(cls, classes::number_symbol(py))? {
        "NumberSymbol"
    } else if subclass(cls, classes::number(py))? {
        "Number"
    } else if subclass(cls, classes::atomic_expr(py))? {
        "AtomicExpr"
    } else if subclass(cls, classes::expr(py))? {
        "Expr"
    } else if subclass(cls, classes::atom(py))? {
        "Atom"
    } else {
        "Basic"
    };
    let key = class_key(cls)?;
    // The `is_<fact>` class attributes, the most derived winning; a
    // non-bool one (a property) unsets the fact.
    let given = PyDict::new(py);
    let mro_value = cls.getattr(pyo3::intern!(py, "__mro__"))?;
    let mro: Vec<Bound<'_, PyAny>> = mro_value.try_iter()?.collect::<PyResult<_>>()?;
    let dicts = mro.iter().map(vars).collect::<PyResult<Vec<_>>>()?;
    // Probe the finite fact vocabulary instead of iterating every method,
    // descriptor and unrelated is_* flag in every base-class dictionary.
    // The first defining dictionary wins, even when its value is non-bool:
    // a derived property must still unset an inherited boolean assumption.
    let mut defined = Vec::with_capacity(Fact::ALL.len());
    let attr_names = super::class_facts::attr_names(py);
    for (i, fact) in Fact::ALL.iter().map(|f| f.name()).enumerate() {
        let attr = attr_names[i].bind(py);
        let mut found = false;
        for dict in &dicts {
            if dict.contains(attr)? {
                let value = dict.get_item(attr)?;
                if value.is_instance_of::<pyo3::types::PyBool>() {
                    given.set_item(fact, &value)?;
                }
                // bela's own `is_<fact>` property is the engine's answer,
                // not a user hook.
                found = !is_fact_property(&value, Fact::from_name(fact).expect("a fact"))?;
                break;
            }
        }
        defined.push(found);
    }
    // Mapping proxies stay live when a descriptor adds/removes class
    // attributes. Reuse them only for an ordinary metaclass and the SAME
    // MRO tuple; dynamic metaclasses and changed bases use live discovery.
    // Keep is_core dynamic too: __module__ can itself be a descriptor.
    let plain_metaclass = plain_metaclass(cls)?;
    let defines_hook = |name: &str| -> PyResult<bool> {
        if plain_metaclass && cls.getattr(pyo3::intern!(py, "__mro__"))?.is(&mro_value) {
            let name = PyString::new(py, name);
            for (klass, dict) in mro.iter().zip(&dicts) {
                if dict.contains(&name)? {
                    return Ok(!is_core(klass)?
                        || klass.is(&classes::assoc_op(py)?)
                        || klass.is(&classes::lattice_op(py)?)
                        || klass.is(&classes::number_symbol(py)?));
                }
            }
            Ok(false)
        } else {
            defines(cls, name)
        }
    };
    let property = classes::py_property(py)?;
    let mut fact_hooks = vec![];
    for (f, present) in Fact::ALL.iter().map(|f| f.name()).zip(defined) {
        if given.contains(f)? {
            continue;
        }
        // With an ordinary metaclass, an absent MRO attribute cannot be a
        // property. Avoid constructing/discarding AttributeError per fact.
        // Custom metaclasses can synthesize attributes, so still query them.
        let prop = if present || !plain_metaclass {
            match cls.getattr(format!("is_{f}")) {
                Ok(v) => {
                    v.is_instance(&property)?
                        && !is_fact_property(&v, Fact::from_name(f).expect("a fact"))?
                }
                Err(_) => false,
            }
        } else {
            false
        };
        if prop || defines_hook(&format!("_eval_is_{f}"))? {
            fact_hooks.push(f);
        }
    }
    let mut hooks: Vec<String> = vec![];
    if !cls
        .getattr("__new__")?
        .is(&classes::basic(py)?.getattr("__new__")?)
    {
        hooks.push("rebuild".into());
    }
    for (name, method) in METHOD_HOOKS {
        if defines_hook(method)? {
            hooks.push(name.into());
        }
    }
    for h in EXPAND_HINTS {
        if defines_hook(&format!("_eval_expand_{h}"))? {
            hooks.push(format!("expand_{h}"));
        }
    }
    if cls
        .getattr("_diff_wrt")
        .is_ok_and(|v| v.is(pyo3::types::PyBool::new(py, true)))
    {
        hooks.push("diff_wrt".into());
    }
    if cls
        .getattr("is_scalar")
        .is_ok_and(|v| v.is(pyo3::types::PyBool::new(py, false)))
    {
        hooks.push("not_scalar".into());
    }
    if defines_hook("free_symbols")? {
        hooks.push("free_symbols".into());
    }
    if defines_hook("bound_symbols")? {
        hooks.push("bound_symbols".into());
    }
    let mut richcmp = false;
    for method in ["__lt__", "__le__", "__gt__", "__ge__"] {
        richcmp |= defines_hook(method)?;
    }
    if richcmp {
        hooks.push("richcmp".into());
    }
    if defines_hook("func")? {
        hooks.push("func".into());
    }
    if subclass(cls, classes::lattice_op(py))? {
        hooks.push("lattice".into());
    }
    if subclass(cls, classes::boolean(py))? {
        hooks.push("boolean".into());
    }
    if cls
        .getattr("_bela_predicate")
        .map_or(Ok(false), |v| v.is_truthy())?
    {
        hooks.push("predicate".into());
    }
    // A class whose instances take their first argument's knowledge base
    // (SymPy's `self._assumptions = expr._assumptions` in `__init__`).
    if cls
        .getattr("_bela_delegate_facts")
        .map_or(Ok(false), |v| v.is_truthy())?
    {
        hooks.push("delegate_facts".into());
    }
    let precedence = match cls.getattr(pyo3::intern!(cls.py(), "precedence")) {
        Ok(p) if p.is_instance_of::<PyInt>() && !p.is_instance_of::<pyo3::types::PyBool>() => {
            Some(p.extract::<u32>()?)
        }
        _ => None,
    };
    let hooks: Vec<&str> = hooks.iter().map(String::as_str).collect();
    let handle = opaque_class(
        cls,
        key,
        kind,
        precedence,
        Some(&given),
        &fact_hooks,
        &hooks,
    )?;
    let handle = Bound::new(py, handle)?.into_any();
    py.get_type::<PyType>()
        .getattr("__setattr__")?
        .call1((cls, "_bela_class", &handle))?;
    Ok(handle)
}

/// `cls._bela_class`, registering `cls` first if needed.
pub(crate) fn handle<'py>(cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyAny>> {
    match vars(cls)?.get_item(pyo3::intern!(cls.py(), "_bela_class")) {
        Ok(h) if !h.is_none() => Ok(h),
        _ => opaque_register(cls),
    }
}

/// `Basic.__new__(cls, *args)`: an unevaluated instance of `cls` with the
/// arguments `args`, as in SymPy. User subclasses of `Basic` and `Expr`
/// call it from their own `__new__`.
#[pyfunction]
#[pyo3(signature = (cls, *args, **kwargs), text_signature = "(cls, *args)")]
fn basic_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    // SymPy's `Basic.__new__(cls, *args)` takes no keywords; CPython
    // names the first one given.
    if let Some((k, _)) = kwargs.and_then(|k| k.iter().next()) {
        return Err(PyTypeError::new_err(format!(
            "Basic.__new__() got an unexpected keyword argument '{}'",
            k.str()?
        )));
    }
    basic_new_from(cls, args)
}

/// [`basic_new`] for Rust callers.
pub(crate) fn basic_new_from<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let mut items = Vec::with_capacity(args.len());
    for a in args.iter() {
        if let Ok(e) = a.cast::<PyExpr>() {
            items.push(crate::operand(e));
            continue;
        }
        // SymPy's `Basic.__new__` converts nothing. An object with its own
        // conversion may use this very class for it, which would not end.
        if crate::core::sympify::converts_itself(&a)? {
            items.push(crate::core::sympify::raw_object::hold(&a)?);
            continue;
        }
        match sympify_strict(&a) {
            Ok(v) => items.push(crate::require(&v)?),
            // SymPy's `Basic.__new__` keeps any object among its `args`
            // as it is (`Dagger(None)`, `Orienter([1])`, `MediumN('m',
            // 2)`; G24, A7.3b): a node standing for that object, which
            // `args` hands out again (the same object, so a list edited
            // in place shows the edit).
            Err(e) if a.is_none() || is_sympify_error(py, &e)? => {
                items.push(crate::core::sympify::raw_object::hold(&a)?);
            }
            Err(e) => return Err(e),
        }
    }
    // `Basic.__new__(Add, *args)` (as `sympy.strategies` rebuilds nodes):
    // an Add or Mul with exactly these arguments, unevaluated.
    for native in [classes::add(py)?, classes::mul(py)?] {
        if cls.is(&native) {
            let args = PyList::new(py, items.into_iter().map(crate::Out))?;
            return cls.call_method1(pyo3::intern!(py, "_from_args"), (args,));
        }
    }
    let handle = handle(cls)?;
    let handle = handle.cast::<PyOpaqueClass>()?;
    let obj = crate::opaque::opaque_new_exprs_args(py, handle.get(), &items, args)?;
    // The source's `_assumptions`, `_mhash`, `_args` writes, seen by a
    // class overriding `__setattr__` (G24).
    super::source_slots::source_writes(cls, &obj, args)?;
    Ok(obj)
}

/// `_hashable_content()` items as an expression standing for them: SymPy
/// objects, ints and strings by value, tuples item by item, and any other
/// Python object (a class, a function) by identity.
pub(crate) fn content_key(obj: &Bound<'_, PyAny>) -> PyResult<Expr> {
    let c = crate::ctx();
    if let Ok(e) = obj.cast::<PyExpr>() {
        return Ok(e.get().inner.clone());
    }
    if let Ok(s) = obj.cast::<PyString>() {
        return Ok(c.str_atom(&format!("str:{}", s.to_str()?)));
    }
    if obj.is_instance_of::<PyInt>()
        && !obj.is_instance_of::<pyo3::types::PyBool>()
        && let Ok(i) = obj.extract::<i64>()
    {
        return Ok(c.integer(i));
    }
    if let Ok(t) = obj.cast::<PyTuple>() {
        let items = t
            .iter()
            .map(|x| content_key(&x))
            .collect::<PyResult<Vec<_>>>()?;
        return c.tuple(&items).map_err(crate::err);
    }
    let id = obj.as_ptr() as usize;
    Ok(c.str_atom(&format!("object:{id:#x}")))
}

/// `Basic.__new__(cls, *args)` for a class whose `_hashable_content()`
/// is `content` rather than its arguments (`OracleGateFunction`, an
/// `Atom` holding a callable): instances with equal content are equal,
/// those with different content distinct objects.
#[pyfunction]
fn basic_new_keyed<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    content: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let handle = handle(cls)?;
    let handle = handle.cast::<PyOpaqueClass>()?;
    let items = args
        .iter()
        .map(|a| crate::require(&sympify_strict(&a)?))
        .collect::<PyResult<Vec<_>>>()?;
    let key = content_key(content)?;
    crate::opaque::opaque_new_keyed(py, handle.get(), &items, &key)
}

/// The hints `_eval_expand_<hint>` is called with, as `Expr.expand()`
/// passes them.
fn expand_kwargs(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let d = PyDict::new(py);
    for k in [
        "power_base",
        "power_exp",
        "mul",
        "log",
        "multinomial",
        "basic",
    ] {
        d.set_item(k, true)?;
    }
    Ok(d)
}

/// Call a user class's hook `kind` on `obj` for the Rust core; None means
/// no answer.
pub(crate) fn opaque_hook<'py>(
    py: Python<'py>,
    kind: &str,
    obj: &Bound<'py, PyAny>,
    args: &[Py<PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    let args = PyTuple::new(py, args)?;
    match kind {
        "fact" => {
            let name: String = args.get_item(0)?.extract()?;
            match obj.getattr(format!("_eval_is_{name}")) {
                Ok(m) if !m.is_none() => m.call0(),
                Ok(_) => obj.getattr(format!("is_{name}")),
                Err(e) if e.is_instance_of::<PyAttributeError>(py) => {
                    obj.getattr(format!("is_{name}"))
                }
                Err(e) => Err(e),
            }
        }
        "subs" => obj.call_method1(pyo3::intern!(obj.py(), "_eval_subs"), args),
        "derivative" => obj.call_method1(pyo3::intern!(obj.py(), "_eval_derivative"), args),
        "expand" => {
            let hint: String = args.get_item(0)?.extract()?;
            obj.getattr(format!("_eval_expand_{hint}"))?
                .call((), Some(&expand_kwargs(py)?))
        }
        "evalf" => obj.call_method1(pyo3::intern!(obj.py(), "_eval_evalf"), args),
        "as_real_imag" => obj.call_method0(pyo3::intern!(obj.py(), "as_real_imag")),
        "power" => obj.call_method1(pyo3::intern!(obj.py(), "_eval_power"), args),
        "conjugate" => obj.call_method0(pyo3::intern!(obj.py(), "_eval_conjugate")),
        "adjoint" => obj.call_method0(pyo3::intern!(obj.py(), "_eval_adjoint")),
        "free_symbols" => obj.getattr(pyo3::intern!(obj.py(), "free_symbols")),
        "bound_symbols" => obj.getattr(pyo3::intern!(obj.py(), "bound_symbols")),
        "str" => {
            // The node is being printed, so its arguments print nested
            // (as StrPrinter._print has entered it).
            let printer = classes::str_printer(py)?.call0()?;
            printer.setattr("_print_level", 1)?;
            obj.call_method1(pyo3::intern!(obj.py(), "_sympystr"), (printer,))
        }
        "repr" => obj.call_method1(
            pyo3::intern!(obj.py(), "_sympyrepr"),
            (classes::repr_printer(py)?.call0()?,),
        ),
        _ => Err(PyValueError::new_err(format!("unknown hook {kind:?}"))),
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(is_core, m)?)?;
    m.add_function(wrap_pyfunction!(defines, m)?)?;
    m.add_function(wrap_pyfunction!(opaque_register, m)?)?;
    m.add_function(wrap_pyfunction!(basic_new, m)?)?;
    m.add_function(wrap_pyfunction!(basic_new_keyed, m)?)?;
    Ok(())
}

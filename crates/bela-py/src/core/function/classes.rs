//! The function classes: `FunctionClass`'s registration of a new class
//! (`_class_created`), `nargs`, `UndefinedFunction` (`Function("f")`),
//! the constructors of `Function`, `AppliedUndef`, `DefinedFunction`
//! and `WildFunction`, and the hooks the engine calls on a user
//! `Function` subclass.

use crate::attr::AttrExt as _;
use bela_core::function::FunctionHead;
use bela_core::{Expr, Func, Node};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PySequence, PyString, PyTuple, PyType};

use crate::core::basic::{has_own, is_core, vars};
use crate::core::classes;
use crate::core::symbol::with_assumptions;
use crate::core::sympify::sympify_value;
use crate::{Out, PyHead, ctx, err, given_assumptions, require};

/// `cls._nargs`: the argument counts a function class accepts, sorted,
/// or None for any.
fn own_nargs(cls: &Bound<'_, PyAny>) -> PyResult<Option<Vec<usize>>> {
    let n = cls.getattr(pyo3::intern!(cls.py(), "_nargs"))?;
    if n.is_none() {
        Ok(None)
    } else {
        n.extract().map(Some)
    }
}

/// A `nargs` value as SymPy canonicalizes it: a sequence to its sorted
/// distinct counts (it may not be empty), an integer to itself, None
/// (any number) as is.
fn canonical_nargs(n: &Bound<'_, PyAny>) -> PyResult<Option<Vec<usize>>> {
    if n.is_none() {
        return Ok(None);
    }
    if let Ok(seq) = n.cast::<PySequence>()
        && !n.is_instance_of::<PyString>()
    {
        let mut v = Vec::new();
        for i in seq.try_iter()? {
            v.push(as_count(&i?)?);
        }
        if v.is_empty() {
            return Err(PyValueError::new_err(format!(
                "Incorrectly specified nargs as {}: if there are no arguments, it should be \
                 `nargs = 0`; if there are any number of arguments, it should be `nargs = None`",
                n.str()?
            )));
        }
        return Ok(Some(bela_native::ops::slim_co2_function::canonical_counts(
            v,
        )));
    }
    if n.is_instance_of::<pyo3::types::PySet>() || n.is_instance_of::<pyo3::types::PyFrozenSet>() {
        let v = n
            .try_iter()?
            .map(|i| as_count(&i?))
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(Some(bela_native::ops::slim_co2_function::canonical_counts(
            v,
        )));
    }
    Ok(Some(vec![as_count(n)?]))
}

/// `as_int(n)` as an argument count.
fn as_count(n: &Bound<'_, PyAny>) -> PyResult<usize> {
    classes::as_int(n.py())?.call1((n,))?.extract()
}

/// The argument counts of `cls.eval`'s signature (SymPy's `arity`): None
/// with `*args`, else from the required to all positional parameters.
fn eval_arity(cls: &Bound<'_, PyAny>) -> PyResult<Option<Vec<usize>>> {
    let py = cls.py();
    let Ok(ev) = cls.getattr("eval") else {
        return Ok(None);
    };
    let Ok(sig) = py.import("inspect")?.getattr("signature")?.call1((ev,)) else {
        return Ok(None);
    };
    bela_native::ops::slim_c1_function::eval_arity_counts(
        sig.getattr("parameters")?
            .call_method0("values")?
            .try_iter()?,
        |p| p.getattr("kind")?.extract(),
        |p| Ok(p.getattr("default")?.is(&p.getattr("empty")?)),
    )
}

/// `FunctionClass.__init__`: sets the class's `_nargs` (its `nargs`
/// keyword or attribute, else its `eval` signature's counts, else its
/// base's), checks that `eval` is a classmethod, and registers a user
/// subclass of `Function` with the engine, which then calls its `eval`,
/// `_eval_is_*` and `fdiff` (with its `is_<fact>` attributes as
/// assumptions of every application).
#[pyfunction]
#[pyo3(signature = (cls, ns, kwargs=None))]
fn _class_created(
    cls: &Bound<'_, PyType>,
    ns: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<()> {
    let py = cls.py();
    let core = is_core(cls)?;
    let set = |name: &str, v: Bound<'_, PyAny>| {
        py.get_type::<PyType>()
            .getattr("__setattr__")?
            .call1((cls, name, v))
            .map(drop)
    };
    if ns.contains("eval")?
        && !ns
            .get_item("eval")?
            .is_instance(&py.import("builtins")?.getattr("classmethod")?)?
    {
        return Err(PyTypeError::new_err(
            "eval on Function subclasses should be a class method (defined with @classmethod)",
        ));
    }
    if core && let Some(f) = Func::from_name(&cls.name()?.to_cow()?) {
        remember_core_class(cls, f);
    }
    // The classes of `sympy_bela.functions` get the shared native methods
    // SymPy declares on the class of that name (`sin.eval`, `sin.fdiff`).
    if core && crate::naming::module_of(cls)?.starts_with("sympy_bela.functions.") {
        crate::native::_native_install(cls, &cls.name()?.to_cow()?)?;
    }
    let given = kwargs.map(|k| k.get_item("nargs")).transpose()?.flatten();
    let nargs = match &given {
        Some(n) => canonical_nargs(n)?,
        // bela's built-in functions: SymPy's counts
        None if core => match Func::from_name(&cls.name()?.to_cow()?) {
            Some(f) if f.is_codegen_fn() || cls.is_subclass(&classes::defined_function(py)?)? => {
                f.nargs().map(<[usize]>::to_vec)
            }
            _ => None,
        },
        None if ns.contains("nargs")? => canonical_nargs(&ns.get_item("nargs")?)?,
        None => eval_arity(cls)?,
    };
    // An unset count is the first base's that has one.
    let nargs = match nargs {
        None if given.is_none() && !ns.contains("nargs")? => {
            let mut inherited = None;
            for b in cls.getattr("__mro__")?.try_iter()?.skip(1) {
                let b = b?;
                if has_own(&b, "_nargs")? {
                    inherited = own_nargs(&b)?;
                    break;
                }
            }
            inherited
        }
        n => n,
    };
    set("_nargs", nargs.clone().into_pyobject(py)?.into_any())?;
    // bela's own classes, undefined functions, and applications that
    // aren't functions (a user's Boolean function is a plain Basic).
    if core || ns.contains("_head")? || !cls.is_subclass(&classes::function(py)?)? {
        return Ok(());
    }
    let facts = PyDict::new(py);
    let mro = cls.getattr("__mro__")?;
    for klass in mro.cast::<PyTuple>()?.iter().rev() {
        if is_core(&klass)? {
            continue;
        }
        for item in vars(&klass)?.call_method0("items")?.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let Ok(k) = k.extract::<&str>() else {
                continue;
            };
            if let Some(fact) = k.strip_prefix("is_")
                && bela_core::assume::Fact::from_name(fact).is_some()
                && v.is_instance_of::<pyo3::types::PyBool>()
            {
                facts.set_item(fact, v)?;
            }
        }
    }
    // A subclass of a built-in function (`class R(Abs)`) inherits it.
    let mut base = None;
    let defined = classes::defined_function(py)?;
    for klass in mro.cast::<PyTuple>()?.iter().skip(1) {
        if is_core(&klass)? && klass.cast::<PyType>()?.is_subclass(&defined)? {
            base = Func::from_name(&core_func_name(klass.cast::<PyType>()?)?);
            break;
        }
    }
    let head = crate::defined_head(
        &cls.name()?.to_cow()?,
        nargs,
        Some(&facts),
        cls.clone().into_any().unbind(),
        base,
    )?;
    let head = Bound::new(py, head)?;
    set("_head", head.clone().into_any())?;
    crate::_register_function(head.get(), cls)
}

/// `cls.nargs`: the argument counts as a `FiniteSet`, or `Naturals0` for
/// any number, as in SymPy.
#[pyfunction]
fn class_nargs<'py>(cls: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    // cached on the class
    let key = pyo3::intern!(py, "_nargs_set");
    if let Ok(s) = vars(cls)?
        .cast::<pyo3::types::PyMappingProxy>()?
        .get_item(key)
    {
        return Ok(s);
    }
    let s = nargs_set(py, own_nargs(cls)?.as_deref())?;
    py.get_type::<PyType>()
        .getattr("__setattr__")?
        .call1((cls, key, &s))?;
    Ok(s)
}

fn nargs_set<'py>(py: Python<'py>, n: Option<&[usize]>) -> PyResult<Bound<'py, PyAny>> {
    match n {
        Some(n) if !n.is_empty() => classes::finite_set(py)?.call1(PyTuple::new(py, n)?),
        _ => classes::s(py, "Naturals0"),
    }
}

/// `f(x).nargs`: its class's.
#[pyfunction]
fn instance_nargs<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    e.get_type().getattr("nargs")
}

/// Whether the function `f` (a class, a `Lambda`, ...) accepts `n`
/// arguments: `n in f.nargs`, all counts when it has none.
pub(crate) fn accepts(f: &Bound<'_, PyAny>, n: usize) -> PyResult<bool> {
    if f.is_instance(&classes::function_class(f.py())?)? {
        return Ok(own_nargs(f)?.is_none_or(|v| v.contains(&n)));
    }
    match f.getattr("nargs") {
        Ok(s) if !s.is_none() => s.contains(n),
        _ => Ok(true),
    }
}

/// The class of `Function(name)` for each head, so that `Function("f") is
/// Function("f")`.
fn undefined_classes(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CELL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CELL.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

/// `UndefinedFunction.__new__(mcl, name, **kwargs)`, SymPy's
/// `Function(name, **assumptions)`: the class of `f(x)`, one per name,
/// assumptions and `nargs`. `name` may be a `Symbol`, whose assumptions
/// are merged in.
#[pyfunction]
#[pyo3(signature = (mcl, name, bases=None, ns=None, **kwargs))]
fn undefined_new<'py>(
    mcl: &Bound<'py, PyType>,
    name: &Bound<'py, PyAny>,
    bases: Option<&Bound<'py, PyAny>>,
    ns: Option<&Bound<'py, PyAny>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let _ = (bases, ns);
    let py = mcl.py();
    let assumptions = PyDict::new(py);
    let name = if name.is_instance(&classes::symbol(py)?)? {
        // `name._merge(assumptions)`: all of the symbol's assumptions,
        // commutativity included (so `Function(Symbol("f")) != Function("f")`).
        assumptions.update(
            name.getattr("assumptions0")?
                .cast::<pyo3::types::PyMapping>()?,
        )?;
        name.getattr("name")?.extract::<String>()?
    } else if let Ok(n) = name.extract::<String>() {
        n
    } else {
        return Err(PyTypeError::new_err("expecting string or Symbol for name"));
    };
    let mut nargs = None;
    // `_filter_assumptions`: keywords other than assumptions become class
    // attributes (`is_real=True`, `fdiff=...`, `eval=...`).
    let extra = PyDict::new(py);
    if let Some(k) = kwargs {
        for (key, v) in k.iter() {
            if key.extract::<&str>()? == "nargs" {
                nargs = canonical_nargs(&v)?;
                continue;
            }
            if bela_core::assume::Fact::from_name(key.extract::<&str>()?).is_none() {
                extra.set_item(&key, &v)?;
                continue;
            }
            if !v.is_none()
                && let Some(old) = assumptions.get_item(&key)?
                && !old.eq(v.is_truthy()?)?
            {
                return Err(PyValueError::new_err(format!(
                    "non-matching assumptions for {key}: existing value is {} and new value is {}",
                    old.str()?,
                    v.is_truthy()?
                )));
            }
            assumptions.set_item(key, v)?;
        }
    }
    if !extra.is_empty() {
        return undefined_with_attributes(mcl, &name, &assumptions, &extra, nargs);
    }
    let head = with_assumptions(py, || {
        let given = given_assumptions(Some(&assumptions))?;
        FunctionHead::undefined_with_nargs(&name, &given, nargs.as_deref()).map_err(err)
    })?;
    wrap_undefined_head(mcl, head)
}

/// The `_sage_` of an undefined function's class. SymPy's `UndefinedFunction`
/// also gives each new class the module's helper.
fn undefined_sage_helper(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    py.import(pyo3::intern!(py, "sympy_bela.core.function"))?
        .getattr(pyo3::intern!(py, "_undef_sage_helper"))
}

/// Bind an existing engine head without reconstructing it from Python flags.
fn wrap_undefined_head<'py>(
    mcl: &Bound<'py, PyType>,
    head: FunctionHead,
) -> PyResult<Bound<'py, PyAny>> {
    let py = mcl.py();
    let id = head.id();
    let native = head.native_declaration().is_some();
    if native {
        if let Some(cls) = crate::registered_function(py, id) {
            return Ok(cls.into_bound(py).into_any());
        }
    } else if let Some(cls) = undefined_classes(py).get_item(id)? {
        return Ok(cls);
    }
    let name = head.name().to_owned();
    let nargs = head.nargs().map(<[_]>::to_vec);
    let head = Bound::new(py, PyHead { inner: head })?;
    // No `__slots__`: as SymPy's `UndefinedFunction` classes, applications
    // take attributes of their own.
    let ns = PyDict::new(py);
    ns.set_item("_head", &head)?;
    ns.set_item("__module__", "sympy_bela.core.function")?;
    ns.set_item("_sage_", undefined_sage_helper(py)?)?;
    ns.set_item("name", &name)?;
    ns.set_item("_nargs", nargs)?;
    // the class's `is_<fact>`, as SymPy's UndefinedFunction: all the
    // deduced facts, commutativity only if given
    let commutative_given = head
        .get()
        .inner
        .given()
        .iter()
        .any(|(f, _)| *f == bela_core::assume::Fact::Commutative);
    if !head.get().inner.given().is_empty() {
        for (f, v) in head.get().inner.assumptions() {
            if *f == bela_core::assume::Fact::Commutative && !commutative_given {
                continue;
            }
            ns.set_item(format!("is_{}", f.name()), *v)?;
        }
    }
    let bases = PyTuple::new(py, [classes::applied_undef(py)?])?;
    let cls = py
        .get_type::<PyType>()
        .call_method1("__new__", (mcl, &name, bases, ns))?;
    crate::_register_function(head.get(), cls.cast::<PyType>()?)?;
    if !native {
        undefined_classes(py).set_item(id, &cls)?;
    }
    Ok(cls)
}

/// Attribute values may be unhashable (notably `sympy_bela={...}`). Bucket by
/// the function's ordinary signature, then compare the keyword mappings
/// by Python equality. Reusing the class also reuses its kernel head, so
/// class hashes and applications agree without hashing mutable metadata.
fn attributed_undefined_classes(py: Python<'_>) -> &Bound<'_, PyDict> {
    static CELL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    CELL.get_or_init(py, || PyDict::new(py).unbind()).bind(py)
}

/// `Function(name, **kwargs)` with keywords that aren't assumptions: an
/// undefined function class with them as class attributes, whose
/// `is_<fact>` attributes are assumptions of its applications and whose
/// methods (`fdiff`, `eval`) the engine calls, as for a `Function`
/// subclass. (SymPy keeps these keywords in the class's identity, so it
/// is a class of its own.)
fn undefined_with_attributes<'py>(
    mcl: &Bound<'py, PyType>,
    name: &str,
    assumptions: &Bound<'py, PyDict>,
    extra: &Bound<'py, PyDict>,
    nargs: Option<Vec<usize>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = mcl.py();
    let given = given_assumptions(Some(assumptions))?;
    let ordinary = with_assumptions(py, || {
        FunctionHead::undefined_with_nargs(name, &given, nargs.as_deref()).map_err(err)
    })?;
    let deductions = PyTuple::new(
        py,
        ordinary
            .assumptions()
            .iter()
            .map(|(fact, value)| (fact.name(), *value)),
    )?;
    let commutative_given = given
        .iter()
        .any(|(fact, _)| *fact == bela_core::assume::Fact::Commutative);
    let arity = nargs.as_ref().map(|n| PyTuple::new(py, n)).transpose()?;
    let key = (mcl, name, deductions, commutative_given, arity);
    let cache = attributed_undefined_classes(py);
    let bucket = match cache.get_item(&key)? {
        Some(bucket) => bucket.cast_into::<PyList>()?,
        None => {
            let bucket = PyList::empty(py);
            cache.set_item(key, &bucket)?;
            bucket
        }
    };
    for previous in bucket.iter() {
        let (keywords, cls) = previous.extract::<(Bound<'_, PyDict>, Bound<'_, PyAny>)>()?;
        if keywords.eq(extra).unwrap_or(false) {
            return Ok(cls);
        }
    }

    let facts = assumptions.copy()?;
    for (k, v) in extra.iter() {
        if let Some(fact) = k.extract::<&str>()?.strip_prefix("is_")
            && bela_core::assume::Fact::from_name(fact).is_some()
            && v.is_instance_of::<pyo3::types::PyBool>()
        {
            facts.set_item(fact, &v)?;
        }
    }
    let ns = PyDict::new(py);
    ns.set_item("__module__", "sympy_bela.core.function")?;
    ns.set_item("_sage_", undefined_sage_helper(py)?)?;
    ns.set_item("name", name)?;
    ns.set_item("_nargs", nargs.clone())?;
    ns.update(extra.as_mapping())?;
    for (f, v) in facts.iter() {
        ns.set_item(format!("is_{}", f.extract::<&str>()?), v)?;
    }
    let bases = PyTuple::new(py, [classes::applied_undef(py)?])?;
    let cls = py
        .get_type::<PyType>()
        .call_method1("__new__", (mcl, name, bases, &ns))?;
    let head = with_assumptions(py, || {
        crate::undefined_head_with_hooks(name, nargs, Some(&facts), cls.clone().unbind())
    })?;
    let head = Bound::new(py, head)?;
    py.get_type::<PyType>()
        .getattr("__setattr__")?
        .call1((&cls, "_head", &head))?;
    crate::_register_function(head.get(), cls.cast::<PyType>()?)?;
    bucket.append((extra, &cls))?;
    Ok(cls)
}

/// The pickling of an undefined function class (registered with
/// `copyreg` for `UndefinedFunction`, as SymPy's `_reduce_undef`):
/// `(_rebuild_undef, (name, kwargs))`, the keywords being the given
/// assumptions and `nargs`.
#[pyfunction]
fn _reduce_undef<'py>(cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyTuple>> {
    let py = cls.py();
    let head = vars(cls)?.get_item("_head")?;
    let head = head.cast::<PyHead>()?;
    if head.get().inner.native_declaration().is_some() {
        return Err(PyTypeError::new_err(
            "native Function declarations do not support pickling",
        ));
    }
    let kwargs = PyDict::new(py);
    for (f, v) in head.get().inner.given() {
        kwargs.set_item(f.name(), *v)?;
    }
    if let Some(n) = head.get().inner.nargs() {
        kwargs.set_item("nargs", PyTuple::new(py, n)?)?;
    }
    let rebuild = py
        .import("sympy_bela._sympy_bela.core.function")?
        .getattr("_rebuild_undef")?;
    PyTuple::new(
        py,
        [
            rebuild,
            PyTuple::new(py, [cls.name()?.into_any(), kwargs.into_any()])?.into_any(),
        ],
    )
}

/// The class of an undefined function head the engine made without one
/// (`sympify("f(x)")` before any `Function("f")`): `Function(name,
/// **given, nargs=...)`, which registers it for the head.
pub(crate) fn undefined_class_of<'py>(
    py: Python<'py>,
    head: &FunctionHead,
) -> PyResult<Option<Bound<'py, PyType>>> {
    // A native declaration or an engine defined function (haversine, a
    // formula function) has no Python class of its own: the SymPy view
    // wraps the head, which carries its behaviour.
    if head.native_declaration().is_some() || head.defined_function().is_some() {
        let mcl = classes::undefined_function(py)?.cast_into::<PyType>()?;
        return Ok(Some(
            wrap_undefined_head(&mcl, head.clone())?.cast_into::<PyType>()?,
        ));
    }
    if !head.is_undefined() {
        return Ok(None);
    }
    let kwargs = PyDict::new(py);
    for (f, v) in head.given() {
        kwargs.set_item(f.name(), *v)?;
    }
    if let Some(n) = head.nargs() {
        kwargs.set_item("nargs", PyTuple::new(py, n)?)?;
    }
    let cls = classes::undefined_function(py)?.call((head.name(),), Some(&kwargs))?;
    let same = vars(cls.cast::<PyType>()?)?
        .get_item("_head")
        .ok()
        .and_then(|h| {
            h.cast::<PyHead>()
                .ok()
                .map(|h| h.get().inner.id() == head.id())
        })
        .unwrap_or(false);
    Ok(same.then(|| cls.cast_into::<PyType>()).transpose()?)
}

/// `Function(name, **kwargs)`, unpickling an undefined function class.
#[pyfunction]
fn _rebuild_undef<'py>(
    py: Python<'py>,
    name: &Bound<'py, PyAny>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    classes::undefined_function(py)?.call((name,), Some(kwargs))
}

/// The arguments of a function class's application, sympified (not
/// strictly, as SymPy's `Application`).
fn sympified(args: &Bound<'_, PyTuple>) -> PyResult<Vec<Expr>> {
    args.iter()
        .map(|a| crate::core::sympify::sympify_expr(&a))
        .collect()
}

/// Whether to evaluate, from an `evaluate=` argument and the global
/// setting.
fn evaluate_flag(evaluate: Option<&Bound<'_, PyAny>>) -> PyResult<bool> {
    crate::core::evaluate_arg(evaluate)
}

/// `Function.__new__(cls, *args, evaluate=None)`: `cls(*args)` for a
/// function class with a head (a user subclass or an undefined
/// function), evaluated through its `eval` unless `evaluate=False`;
/// `Function(name, **assumptions)` is `UndefinedFunction(name, ...)`.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None, **options))]
fn function_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    if cls.is(classes::function(py)?) {
        return classes::undefined_function(py)?.call(args, options);
    }
    if let Some(o) = options
        && !o.is_empty()
    {
        let mut keys: Vec<String> = o.keys().extract()?;
        keys.sort();
        return Err(PyTypeError::new_err(format!(
            "unexpected keyword arguments {keys:?}"
        )));
    }
    let head = match vars(cls)?.get_item("_head") {
        Ok(h) if !h.is_none() => h,
        _ if cls.is(classes::applied_undef(py)?) => abstract_head(cls)?.into_any(),
        _ => {
            return Err(PyTypeError::new_err(
                if cls.is(classes::applied_undef(py)?) {
                    "AppliedUndef is applied through Function(name)".to_string()
                } else {
                    format!("{} is not a function that can be applied", cls.name()?)
                },
            ));
        }
    };
    apply_head(head.cast::<PyHead>()?, args, evaluate)
}

/// The head of an abstract function class applied directly, as SymPy
/// allows (`AppliedUndef(1, 2, 3)`, `DefinedFunction(x)`): a function of
/// that class with no `eval`, made once and kept on the class.
fn abstract_head<'py>(cls: &Bound<'py, PyType>) -> PyResult<Bound<'py, PyHead>> {
    let py = cls.py();
    let key = pyo3::intern!(py, "_abstract_head");
    if let Ok(h) = vars(cls)?.get_item(key)
        && let Ok(h) = h.cast_into::<PyHead>()
    {
        return Ok(h);
    }
    let name = cls.name()?;
    let name = name.to_cow()?;
    let unbound = cls.clone().into_any().unbind();
    let none = PyDict::new(py);
    // An `AppliedUndef` stays one (`srepr` prints `Function('AppliedUndef')`).
    let head = if cls.is(classes::applied_undef(py)?) {
        crate::undefined_head_with_hooks(&name, None, Some(&none), unbound)?
    } else {
        crate::defined_head(&name, None, Some(&none), unbound, None)?
    };
    let head = Bound::new(py, head)?;
    py.get_type::<PyType>()
        .getattr("__setattr__")?
        .call1((cls, key, &head))?;
    crate::_register_function(head.get(), cls)?;
    Ok(head)
}

/// `Application.__new__(cls, *args, evaluate=None, nargs=None)`: the
/// arguments sympified, then `cls.eval(*args)` when evaluating, else an
/// unevaluated instance of `cls`, as SymPy's `Application`.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None, nargs=None, **options))]
pub(crate) fn application_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
    nargs: Option<&Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    // SymPy drops a given `nargs` here.
    let _ = nargs;
    if let Some(o) = options
        && !o.is_empty()
    {
        return Err(PyValueError::new_err(format!(
            "Unknown options: {}",
            o.repr()?
        )));
    }
    let items = PyTuple::new(
        py,
        args.iter()
            .map(|a| sympify_value(&a))
            .collect::<PyResult<Vec<_>>>()?,
    )?;
    if evaluate_flag(evaluate)?
        && let Ok(eval) = cls.getattr(pyo3::intern!(py, "eval"))
    {
        let r = eval.call1(&items)?;
        if !r.is_none() {
            return Ok(r);
        }
    }
    crate::core::basic::basic_new_from(cls, &items)
}

/// `cls(*args)` of a function class with the head `head`.
fn apply_head<'py>(
    head: &Bound<'py, PyHead>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = head.py();
    let args = sympified(args)?;
    let c = ctx();
    let r = if evaluate_flag(evaluate)? {
        let r = c.apply(&head.get().inner, &args);
        crate::take_callback_error()?;
        r
    } else {
        c.apply_unevaluated(&head.get().inner, &args)
    };
    // SymPy's cached `Function.__new__`: a new object after `clear_cache()`.
    crate::wrappers::constructed(py, r.map_err(err)?)
}

/// `DefinedFunction.__new__(cls, *args, evaluate=None)`: a built-in
/// function of bela (`sin(x)`), by its class name.
#[pyfunction]
#[pyo3(signature = (cls, *args, evaluate=None))]
pub(crate) fn defined_new<'py>(
    cls: &Bound<'py, PyType>,
    args: &Bound<'py, PyTuple>,
    evaluate: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    // A built-in function class by identity (`remember_core_class`):
    // SymPy's cached `Function.__new__`, without asking the class where it
    // lives.
    if let Some(f) = core_class(cls)
        && !matches!(f, Func::Transpose | Func::Conjugate | Func::Adjoint)
    {
        let args = sympified(args)?;
        if evaluate_flag(evaluate)? {
            let r = ctx().func(f, &args).map_err(err)?;
            crate::take_callback_error()?;
            return crate::wrappers::constructed_held(py, r);
        }
        return crate::raw_of(f.name(), args)?.into_pyobject(py);
    }
    defined_new_slow(cls, args, evaluate)?.into_pyobject(py)
}

/// [`defined_new`] of a class that is not a remembered built-in function
/// class.
fn defined_new_slow(
    cls: &Bound<'_, PyType>,
    args: &Bound<'_, PyTuple>,
    evaluate: Option<&Bound<'_, PyAny>>,
) -> PyResult<Out> {
    // A user subclass of a built-in function (`class R(Abs)`).
    if !is_core(cls)?
        && let Ok(head) = vars(cls)?.get_item("_head")
        && let Ok(head) = head.cast::<PyHead>()
    {
        return require(&apply_head(head, args, evaluate)?).map(Out);
    }
    let name = core_func_name(cls)?;
    // An abstract class bela has no function for (`DefinedFunction`,
    // `MultiFactorial`): an application with no `eval`, as in SymPy.
    if Func::from_name(&name).is_none() {
        return require(&apply_head(&abstract_head(cls)?, args, evaluate)?).map(Out);
    }
    if args.len() == 1
        && matches!(name.as_ref(), "transpose" | "conjugate" | "adjoint")
        && evaluate_flag(evaluate)?
    {
        let arg = args.get_item(0)?;
        if arg.is_instance(
            &cls.py()
                .import("sympy_bela.tensor.array")?
                .getattr("NDimArray")?,
        )? {
            let result = arg.call_method0(name.as_str())?;
            let result = if result.has_attr("as_immutable")? {
                result.call_method0("as_immutable")?
            } else {
                result
            };
            return Ok(Out(crate::require(&result)?));
        }
    }
    // These constructors accept Python None as raw argument data; its
    // scalar protocol (and any missing-method error) belongs to the engine.
    let args = if matches!(name.as_ref(), "transpose" | "conjugate" | "adjoint") {
        args.iter()
            .map(|a| {
                if a.is_none() {
                    crate::core::sympify::raw_object::hold(&a)
                } else {
                    crate::core::sympify::sympify_expr(&a)
                }
            })
            .collect::<PyResult<Vec<_>>>()?
    } else {
        sympified(args)?
    };
    if evaluate_flag(evaluate)? {
        let f = Func::from_name(&name)
            .ok_or_else(|| PyValueError::new_err(format!("unknown function {name:?}")))?;
        ctx().func(f, &args).map(Out).map_err(err)
    } else {
        crate::raw_of(&name, args)
    }
}

/// The built-in function classes by identity (the address of the class
/// object, which lives as long as the process): SymPy code may rename a
/// class (`physics.quantum.dagger` sets `adjoint.__name__ = "Dagger"`),
/// which doesn't change the function it is.
static CORE_CLASSES: std::sync::RwLock<Option<std::collections::HashMap<usize, Func>>> =
    std::sync::RwLock::new(None);

/// The built-in function of a class remembered by [`remember_core_class`].
pub(crate) fn core_class(cls: &Bound<'_, PyType>) -> Option<Func> {
    let m = CORE_CLASSES.read().unwrap_or_else(|e| e.into_inner());
    m.as_ref()?.get(&(cls.as_ptr() as usize)).copied()
}

fn remember_core_class(cls: &Bound<'_, PyType>, f: Func) {
    let mut m = CORE_CLASSES.write().unwrap_or_else(|e| e.into_inner());
    m.get_or_insert_with(Default::default)
        .insert(cls.as_ptr() as usize, f);
}

/// The name of the built-in function of a class bela defines: its
/// `__name__`, unless the class was renamed.
pub(crate) fn core_func_name(cls: &Bound<'_, PyType>) -> PyResult<String> {
    let name = cls.name()?.to_cow()?.into_owned();
    if Func::from_name(&name).is_some() {
        return Ok(name);
    }
    let m = CORE_CLASSES.read().unwrap_or_else(|e| e.into_inner());
    Ok(m.as_ref()
        .and_then(|m| m.get(&(cls.as_ptr() as usize)))
        .map_or(name, |f| f.name().to_string()))
}

/// `WildFunction.__new__(cls, name, nargs=None, **assumptions)`.
#[pyfunction]
#[pyo3(signature = (_cls, name, nargs=None, **_assumptions))]
fn wild_function_new(
    _cls: &Bound<'_, PyType>,
    name: &Bound<'_, PyAny>,
    nargs: Option<&Bound<'_, PyAny>>,
    _assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<Out> {
    // Its `args` hold the name as a Symbol, which `func(*args)` passes
    // back.
    let name: String = match name.extract::<String>() {
        Ok(s) => s,
        Err(e) => match require(name).ok().map(|n| n.node().clone()) {
            Some(Node::Symbol(s)) => s.name().to_string(),
            _ => return Err(e),
        },
    };
    let name = name.as_str();
    let nargs = match nargs {
        Some(n) => canonical_nargs(n)?,
        None => None,
    };
    Ok(Out(ctx().wild_function(name, nargs)))
}

fn wild_nargs(e: &Bound<'_, PyAny>) -> PyResult<Option<Vec<usize>>> {
    Ok(match require(e)?.node() {
        Node::Symbol(s) => s.wild_function_nargs().map(<[usize]>::to_vec),
        _ => None,
    })
}

/// A WildFunction's `nargs`: the counts it matches, `Naturals0` for any.
#[pyfunction]
fn wild_function_nargs<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    nargs_set(e.py(), wild_nargs(e)?.as_deref())
}

/// A WildFunction's `args`: its name as a `Symbol`, as in SymPy.
#[pyfunction]
fn wild_function_args<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let name = e.getattr("name")?;
    PyTuple::new(py, [classes::symbol(py)?.call1((name,))?])
}

/// `WildFunction.__reduce__`.
#[pyfunction]
fn wild_function_reduce<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    let py = e.py();
    let kwargs = PyDict::new(py);
    if let Some(n) = wild_nargs(e)? {
        kwargs.set_item("nargs", PyTuple::new(py, n)?)?;
    }
    let partial = py.import("functools")?.getattr("partial")?;
    let rebuild = partial.call((e.get_type(),), Some(&kwargs))?;
    PyTuple::new(
        py,
        [rebuild, PyTuple::new(py, [e.getattr("name")?])?.into_any()],
    )
}

/// The default `Function.eval`'s function, to skip calling it.
fn default_eval(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    CELL.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            classes::function(py)?
                .getattr("eval")?
                .getattr("__func__")?
                .unbind(),
        )
    })
    .map(|o| o.bind(py))
}

/// Whether the `name` a user class inherits is a built-in function's own
/// (the shared native `sin.eval`, `sin.fdiff`): the engine applies those
/// itself, so the hook has nothing to call. The first class of the MRO
/// defining `name` decides.
fn inherits_native(cls: &Bound<'_, PyAny>, name: &str) -> PyResult<bool> {
    let py = cls.py();
    for klass in cls.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let Ok(found) = vars(&klass?)?.get_item(name) else {
            continue;
        };
        let function = match found.getattr(pyo3::intern!(py, "__func__")) {
            Ok(f) => f,
            Err(_) => found,
        };
        return Ok(if name == "eval" {
            crate::native::is_core_function_method(&function)
        } else {
            crate::native::is_native_method(&function)
        });
    }
    Ok(false)
}

/// The engine's call of `cls.eval(*args)`: the value, or None to leave
/// the application unevaluated.
pub(crate) fn hook_eval(cls: &Bound<'_, PyAny>, args: &[Expr]) -> PyResult<Option<Expr>> {
    let py = cls.py();
    let ev = cls.getattr(pyo3::intern!(py, "eval"))?;
    let default = default_eval(py)?;
    if ev
        .getattr(pyo3::intern!(py, "__func__"))
        .is_ok_and(|f| f.is(default))
    {
        return Ok(None);
    }
    if inherits_native(cls, "eval")? {
        return Ok(None);
    }
    let r = ev.call1(PyTuple::new(py, args.iter().map(|a| Out(a.clone())))?)?;
    if r.is_none() {
        return Ok(None);
    }
    // `Function._new_`: `_sympify(result)`, so a string is an error.
    require(&crate::core::sympify::sympify_strict(&r)?).map(Some)
}

/// The application `cls(*args, evaluate=False)`.
fn unevaluated<'py>(cls: &Bound<'py, PyAny>, args: &[Expr]) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    let kw = PyDict::new(py);
    kw.set_item("evaluate", false)?;
    cls.call(
        PyTuple::new(py, args.iter().map(|a| Out(a.clone())))?,
        Some(&kw),
    )
}

/// Whether `cls` has an `_eval_evalf` of its own, not the engine's (the
/// core's `EvalfMixin`); a class bela ports as a Python `Function` shell
/// (the biomechanics curves) has its own.
fn own_eval_evalf(cls: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = cls.py();
    for klass in cls.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let klass = klass?;
        if !has_own(&klass, "_eval_evalf")? {
            continue;
        }
        return Ok(!klass.is(py.get_type::<crate::PyExpr>())
            && !crate::naming::module_of(&klass)?.starts_with("sympy_bela.core"));
    }
    Ok(false)
}

/// The engine's call of `e._eval_evalf(prec)` for an application `e` of a
/// user function: the class's own method, else (`Function._eval_evalf`'s
/// fall-back) `Float(cls._imp_(*[a.evalf(prec) for a in e.args]), prec)`.
pub(crate) fn hook_evalf(cls: &Bound<'_, PyAny>, e: &Expr, prec: u32) -> PyResult<Option<Expr>> {
    let py = cls.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    let r = if own_eval_evalf(cls)? {
        obj.call_method1(pyo3::intern!(py, "_eval_evalf"), (prec,))?
    } else if let Some(imp) = cls.get_attr_opt(pyo3::intern!(py, "_imp_"))? {
        let args = obj
            .getattr(pyo3::intern!(py, "args"))?
            .try_iter()?
            .map(|a| a?.call_method1(pyo3::intern!(py, "evalf"), (prec,)))
            .collect::<PyResult<Vec<_>>>()?;
        let v = match imp.call1(PyTuple::new(py, args)?) {
            Ok(v) => v,
            Err(err)
                if err.is_instance_of::<PyTypeError>(py)
                    || err.is_instance_of::<PyValueError>(py) =>
            {
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        match classes::float(py)?.call1((v, prec)) {
            Ok(f) => f,
            Err(err)
                if err.is_instance_of::<PyTypeError>(py)
                    || err.is_instance_of::<PyValueError>(py) =>
            {
                return Ok(None);
            }
            Err(err) => return Err(err),
        }
    } else {
        return Ok(None);
    };
    if r.is_none() {
        return Ok(None);
    }
    crate::core::sympify::sympify_expr(&r).map(Some)
}

/// The engine's call of `cls(*args)._eval_is_<fact>()`.
pub(crate) fn hook_fact(
    cls: &Bound<'_, PyAny>,
    args: &[Expr],
    fact: &str,
) -> PyResult<Option<bool>> {
    let py = cls.py();
    let name = PyString::new(py, &format!("_eval_is_{fact}"));
    let Ok(method) = cls.getattr(&name) else {
        return Ok(None);
    };
    // The inherited one is for a class's own method to call.
    if classes::defined_function(py)?
        .getattr(&name)
        .is_ok_and(|inherited| inherited.is(&method))
    {
        return Ok(None);
    }
    let r = method.call1((unevaluated(cls, args)?,))?;
    if r.is_none() {
        Ok(None)
    } else {
        r.is_truthy().map(Some)
    }
}

/// The engine's call of `e._eval_derivative(s)` for an application `e` of a
/// class that defines the method; None without one.
pub(crate) fn hook_eval_derivative(
    cls: &Bound<'_, PyAny>,
    e: &Expr,
    s: &Expr,
) -> PyResult<Option<Expr>> {
    let py = cls.py();
    let name = pyo3::intern!(py, "_eval_derivative");
    let mut own = false;
    for klass in cls.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let klass = klass?;
        if has_own(&klass, "_eval_derivative")? {
            own = !crate::naming::module_of(&klass)?.starts_with("sympy_bela.");
            break;
        }
    }
    if !own {
        return Ok(None);
    }
    let value = Out(e.clone())
        .into_pyobject(py)?
        .call_method1(name, (Out(s.clone()),))?;
    if value.is_none() {
        return Ok(None);
    }
    crate::core::sympify::sympify_expr(&value).map(Some)
}

/// The engine's call of `cls(*args).fdiff(i + 1)`, or None for SymPy's
/// default derivative.
pub(crate) fn hook_fdiff(
    cls: &Bound<'_, PyAny>,
    args: &[Expr],
    i: usize,
) -> PyResult<Option<Expr>> {
    let py = cls.py();
    if cls
        .getattr(pyo3::intern!(py, "fdiff"))?
        .is(&classes::function(py)?.getattr(pyo3::intern!(py, "fdiff"))?)
    {
        return Ok(None);
    }
    if inherits_native(cls, "fdiff")? {
        return Ok(None);
    }
    let r = match unevaluated(cls, args)?.call_method1(pyo3::intern!(py, "fdiff"), (i + 1,)) {
        Ok(r) => r,
        // `Function._eval_derivative`: an ArgumentIndexError gives the
        // default `Function.fdiff`.
        Err(e)
            if e.is_instance(
                py,
                &py.import("sympy_bela.core.function")?
                    .getattr(pyo3::intern!(py, "ArgumentIndexError"))?,
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    crate::core::sympify::sympify_expr(&r).map(Some)
}

/// `f.taylor_term(n, x, *previous_terms)` of a built-in function `f`
/// (of `log(1 + x)` for `log`), as SymPy's static `taylor_term`.
#[pyfunction]
#[pyo3(signature = (cls, n, x, *previous_terms))]
fn taylor_term(
    py: Python<'_>,
    cls: &Bound<'_, PyAny>,
    n: &Bound<'_, PyAny>,
    x: &Bound<'_, PyAny>,
    previous_terms: &Bound<'_, PyTuple>,
) -> PyResult<Out> {
    let cls = if cls.is_instance_of::<PyType>() {
        cls.clone()
    } else {
        cls.get_type().into_any()
    };
    let name = cls.getattr("__name__")?;
    let prev = match previous_terms.len() {
        0 => None,
        k => Some(sympify_value(&previous_terms.get_item(k - 1)?)?),
    };
    let n: i64 = py
        .import("builtins")?
        .getattr("int")?
        .call1((n,))?
        .extract()?;
    crate::series::taylor_term(
        py,
        &name.extract::<String>()?,
        n,
        &sympify_value(x)?,
        prev.as_ref(),
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_class_created, m)?)?;
    m.add_function(wrap_pyfunction!(class_nargs, m)?)?;
    m.add_function(wrap_pyfunction!(instance_nargs, m)?)?;
    m.add_function(wrap_pyfunction!(undefined_new, m)?)?;
    m.add_function(wrap_pyfunction!(_reduce_undef, m)?)?;
    m.add_function(wrap_pyfunction!(_rebuild_undef, m)?)?;
    m.add_function(wrap_pyfunction!(function_new, m)?)?;
    m.add_function(wrap_pyfunction!(application_new, m)?)?;
    m.add_function(wrap_pyfunction!(defined_new, m)?)?;
    m.add_function(wrap_pyfunction!(wild_function_new, m)?)?;
    m.add_function(wrap_pyfunction!(wild_function_nargs, m)?)?;
    m.add_function(wrap_pyfunction!(wild_function_args, m)?)?;
    m.add_function(wrap_pyfunction!(wild_function_reduce, m)?)?;
    m.add_function(wrap_pyfunction!(taylor_term, m)?)?;
    Ok(())
}

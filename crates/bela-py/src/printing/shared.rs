//! Runtime identity invalidation and value codecs for the shared printer path.
//! Printer eligibility and dispatch decisions live in slim_pr3_shared.
use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyString};
use bela_core::{Context, Error};
use bela_native::ops::slim_pr3_shared as policy;
use bela_native::{Ctx, NativeError, Value};

static LAMBDA_PRINTER: PyOnceLock<(Py<PyAny>, u64)> = PyOnceLock::new();
pub(crate) fn register_lambda_printer(cls: &Bound<'_, pyo3::types::PyType>) -> PyResult<()> {
    let py = cls.py();
    if LAMBDA_PRINTER.get(py).is_some() {
        return Ok(());
    }
    for base in cls
        .getattr("__mro__")?
        .cast::<pyo3::types::PyTuple>()?
        .iter()
    {
        if !crate::native::type_watch::watch(base.cast::<pyo3::types::PyType>()?) {
            return Ok(());
        }
    }
    // SAFETY: cls is live, Python is attached, and the weakref owns no class.
    let weak = unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyWeakref_NewRef(cls.as_ptr(), std::ptr::null_mut()),
        )?
    };
    let _ = LAMBDA_PRINTER.set(py, (weak.unbind(), crate::native::type_watch::epoch()));
    Ok(())
}
fn unchanged_lambda_printer(py: Python<'_>) -> PyResult<bool> {
    let Some((weak, epoch)) = LAMBDA_PRINTER.get(py) else {
        return Ok(false);
    };
    if *epoch != crate::native::type_watch::epoch() {
        return Ok(false);
    }
    let original = weak.bind(py).call0()?;
    let current = py
        .import("sympy_bela.printing.lambdarepr")?
        .getattr("LambdaPrinter")?;
    Ok(!original.is_none() && original.is(&current))
}
fn with_strings(py: Python<'_>, v: &Value) -> Value {
    let each = |xs: &[Value]| xs.iter().map(|x| with_strings(py, x)).collect();
    match v {
        Value::Foreign(_) => match crate::native::convert::foreign(py, v) {
            Some(o) => match crate::native::convert::printed_value(&o) {
                Ok(Some(p)) => with_strings(py, &p),
                _ => v.clone(),
            },
            None => v.clone(),
        },
        Value::List(xs) => Value::List(each(xs)),
        Value::Tuple(xs) => Value::Tuple(each(xs)),
        Value::Set(xs) => Value::Set(each(xs)),
        Value::FrozenSet(xs) => Value::FrozenSet(each(xs)),
        Value::Dict(kv) => Value::Dict(
            kv.iter()
                .map(|(k, x)| (with_strings(py, k), with_strings(py, x)))
                .collect(),
        ),
        _ => v.clone(),
    }
}
fn no_global_settings(py: Python<'_>) -> PyResult<bool> {
    static GLOBAL: PyOnceLock<Py<PyDict>> = PyOnceLock::new();
    let d = GLOBAL.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            py.import("sympy_bela.printing.printer")?
                .getattr("Printer")?
                .getattr("_global_settings")?
                .cast_into::<PyDict>()?
                .unbind(),
        )
    })?;
    Ok(d.bind(py).is_empty())
}
fn dictionary(_: &Ctx<'_>, cls: &Value) -> bela_native::Result<policy::DictionaryMetadata> {
    type Entry = (Py<PyAny>, u64, policy::DictionaryMetadata);
    static CACHE: PyOnceLock<std::sync::Mutex<std::collections::HashMap<usize, Entry>>> =
        PyOnceLock::new();
    crate::host_attach(|py| {
        let result = (|| {
            let cls = crate::native::convert::to_py(py, cls.clone(), None)?;
            let key = cls.as_ptr() as usize;
            let epoch = crate::native::type_watch::epoch();
            let cache = CACHE.get_or_init(py, || Default::default());
            {
                let entries = cache.lock().expect("class metadata cache");
                if let Some((weak, version, metadata)) = entries.get(&key)
                    && *version == epoch
                    && weak.bind(py).call0()?.is(&cls)
                {
                    return Ok(metadata.clone());
                }
            }
            // A class's own dictionary through the type API:
            // `PyObject_GenericGetDict` would write a fresh dict into a
            // static builtin type.
            let d = if cls.is_instance_of::<pyo3::types::PyType>() {
                crate::native::type_watch::dictionary(&cls).ok_or_else(|| {
                    pyo3::exceptions::PyTypeError::new_err("class dictionary unavailable")
                })?
            } else {
                // SAFETY: cls is live; this reads (never mutates) its dictionary.
                unsafe {
                    Bound::from_owned_ptr_or_err(
                        py,
                        pyo3::ffi::PyObject_GenericGetDict(cls.as_ptr(), std::ptr::null_mut()),
                    )?
                }
            }
            .cast_into::<PyDict>()?;
            let metadata: policy::DictionaryMetadata = d
                .iter()
                .map(|(key, method)| {
                    Ok((
                        key.cast::<PyString>()?.to_str()?.to_owned(),
                        super::is_builtin_print_method(&method)
                            || crate::native::is_native_method(&method),
                    ))
                })
                .collect::<PyResult<Vec<_>>>()?
                .into();
            // Cache only dictionary layout/type facts, never attributes or
            // eligibility. Type mutation invalidates the watcher epoch; a
            // weak owner prevents an address-reused type from hitting.
            if let Ok(class) = cls.cast::<pyo3::types::PyType>()
                && crate::native::type_watch::watch(class)
            {
                // SAFETY: cls is live and Python is attached; the weakref owns no class.
                let weak = unsafe {
                    Bound::from_owned_ptr_or_err(
                        py,
                        pyo3::ffi::PyWeakref_NewRef(cls.as_ptr(), std::ptr::null_mut()),
                    )?
                };
                cache.lock().expect("class metadata cache").insert(
                    key,
                    (
                        weak.unbind(),
                        crate::native::type_watch::epoch(),
                        metadata.clone(),
                    ),
                );
            }
            Ok::<_, PyErr>(metadata)
        })();
        result.map_err(|e| NativeError::Core(crate::foreign_errors::foreign(e)))
    })
}
fn native_fraction(py: Python<'_>, printer: &str, value: &Value) -> PyResult<bool> {
    if !policy::fraction_kind(printer) {
        return Ok(false);
    }
    let Some(object) = crate::native::convert::foreign(py, value) else {
        return Ok(false);
    };
    let Some((_, _, _, domain)) = crate::polys::polyclasses::dmf::parts(&object)? else {
        return Ok(false);
    };
    if !matches!(
        &domain,
        bela_polys::domain::Dom::ZZ | bela_polys::domain::Dom::QQ
    ) {
        return Ok(false);
    }
    let host = crate::native::PyHost::new(py);
    let c = Ctx::new(crate::ctx(), &host);
    let object_value = crate::native::convert::retained_value(&object);
    if !policy::fraction_object(&c, &object_value).map_err(|e| crate::native::error(py, e))? {
        return Ok(false);
    }
    let rational = py.get_type::<crate::polys::domains::mpq::Mpq>();
    let domain = crate::polys::domains::wrap_dom(py, domain.clone())?;
    let view = policy::FractionView {
        object: object_value,
        rational: crate::native::convert::retained_value(rational.as_any()),
        domain: crate::native::convert::retained_value(&domain),
        domain_owner: crate::native::convert::retained_value(
            py.get_type::<crate::polys::domains::Domain>().as_any(),
        ),
    };
    policy::fraction_class(&c, printer, view, &policy::TypeCodec { dictionary })
        .map_err(|e| crate::native::error(py, e))
}
pub(crate) fn default_fraction_printer(
    py: Python<'_>,
    printer: &Bound<'_, PyAny>,
    value: &Value,
) -> PyResult<bool> {
    let host = crate::native::PyHost::new(py);
    let c = Ctx::new(crate::ctx(), &host);
    if !policy::fraction_instance(&c, &crate::native::convert::retained_value(printer))
        .map_err(|e| crate::native::error(py, e))?
    {
        return Ok(false);
    }
    native_fraction(py, "sympy.printing.str.StrPrinter", value)
}
/// Check the live dictionary against the defaults already supplied by
/// `StrSettings::default`. Cache only the expected immutable objects, never
/// the class dictionary or the result of checking it.
pub(crate) fn stock_str_defaults(defaults: &Bound<'_, PyDict>) -> bool {
    use pyo3::{ffi, intern};
    static EXPECTED: PyOnceLock<[(Py<PyString>, Py<PyAny>); 8]> = PyOnceLock::new();
    if defaults.len() != 8 {
        return false;
    }
    let py = defaults.py();
    let expected = EXPECTED.get_or_init(py, || {
        let boolean = |b| PyBool::new(py, b).to_owned().into_any().unbind();
        [
            (intern!(py, "order").clone().unbind(), py.None()),
            (
                intern!(py, "full_prec").clone().unbind(),
                intern!(py, "auto").clone().into_any().unbind(),
            ),
            (
                intern!(py, "sympy_integers").clone().unbind(),
                boolean(false),
            ),
            (intern!(py, "abbrev").clone().unbind(), boolean(false)),
            (intern!(py, "perm_cyclic").clone().unbind(), boolean(true)),
            (intern!(py, "min").clone().unbind(), py.None()),
            (intern!(py, "max").clone().unbind(), py.None()),
            (intern!(py, "dps").clone().unbind(), py.None()),
        ]
    });
    let mut pos = 0;
    let mut key = std::ptr::null_mut();
    let mut value = std::ptr::null_mut();
    expected.iter().all(|(name, default)| {
        // SAFETY: the exact dictionary is live and the GIL is held. Only
        // pointers are compared; no Python code runs and nothing is retained.
        let found =
            unsafe { ffi::PyDict_Next(defaults.as_ptr(), &mut pos, &mut key, &mut value) != 0 };
        found && key == name.as_ptr() && value == default.as_ptr()
    })
}

pub(crate) fn doprint(
    py: Python<'_>,
    host: &dyn bela_native::Host,
    c: &Context,
    printer: &str,
    settings: &[(String, Value)],
    expr: &Value,
    assign_to: Option<&Value>,
) -> Result<Option<Value>, NativeError> {
    let py_err = |e: PyErr| NativeError::Core(crate::foreign_errors::foreign(e));
    if printer == "sympy.printing.lambdarepr.LambdaPrinter"
        && !unchanged_lambda_printer(py).map_err(py_err)?
    {
        return Ok(None);
    }
    let expr = &with_strings(py, expr);
    let assign_to = assign_to.map(|v| with_strings(py, v));
    let assign_to = assign_to.as_ref();
    let fraction = native_fraction(py, printer, expr).map_err(py_err)?;
    let Some(exprs) = policy::candidates(expr, settings, assign_to, fraction) else {
        return Ok(None);
    };
    if !no_global_settings(py).map_err(py_err)? {
        return Ok(None);
    }
    // Project live type metadata directly, without a hosted class allocation
    // per node. In particular, do not cache a printer's mutable printmethod.
    let (module, class) = printer.rsplit_once('.').unwrap_or(("", printer));
    let module = crate::naming::sympy_module_path(module);
    let cls = py
        .import(module.as_ref())
        .map_err(py_err)?
        .getattr(class)
        .map_err(py_err)?;
    // These class dictionaries are public mutable defaults. Resolve them
    // before using the host-independent string printer settings decoder.
    let merged;
    let settings = if matches!(class, "StrPrinter" | "StrReprPrinter") {
        let defaults = cls
            .getattr(pyo3::intern!(py, "_default_settings"))
            .map_err(py_err)?;
        let Ok(defaults) = defaults.cast_exact::<PyDict>() else {
            return Ok(None);
        };
        if stock_str_defaults(defaults) {
            settings
        } else {
            let mut entries = Vec::with_capacity(defaults.len() + settings.len());
            for (key, value) in defaults.iter() {
                let Ok(key) = key.extract::<String>() else {
                    return Ok(None);
                };
                if !settings.iter().any(|(given, _)| *given == key) {
                    entries.push((
                        key,
                        crate::native::convert::to_value(&value).map_err(py_err)?,
                    ));
                }
            }
            entries.extend_from_slice(settings);
            if policy::candidates(expr, &entries, assign_to, fraction).is_none() {
                return Ok(None);
            }
            merged = entries;
            &merged[..]
        }
    } else {
        settings
    };
    let pm = cls
        .getattr(pyo3::intern!(py, "printmethod"))
        .map_err(py_err)?;
    let pm = if pm.is_none() {
        None
    } else {
        Some(pm.cast_into::<PyString>().map_err(|e| py_err(e.into()))?)
    };
    let pm_text = pm
        .as_ref()
        .map(|p| p.to_str())
        .transpose()
        .map_err(py_err)?;
    let mut seen = HashSet::new();
    if policy::host_prints_with(&exprs, pm_text, |node, _| {
        let cls = if matches!(node.node(), bela_core::Node::Apply(_, _)) {
            // Boxing a dynamic application registers its actual function class;
            // it need not exist as an attribute of the public bela module.
            crate::native::convert::to_py(py, host.class_of(&Value::Expr(node.clone()))?, None)
                .map_err(py_err)?
        } else {
            crate::wrappers::class_of(py, node).into_any()
        };
        if !seen.insert(cls.as_ptr() as usize) {
            return Ok(false);
        }
        crate::attr::hasattr(cls.as_any(), pm.as_ref().expect("printmethod")).map_err(py_err)
    })? {
        return Ok(None);
    }
    let _digits = super::digits::scope(py).map_err(py_err)?;
    match bela_native::ops::printing::native_doprint(host, c, printer, settings, expr, assign_to) {
        Err(NativeError::Core(Error::Unsupported(_))) => Ok(None),
        r => r.map(Some),
    }
}

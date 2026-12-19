//! Runtime object construction for native free-group data. No symbol
//! parsing, generator algebra or cache-key calculation belongs here.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_native::Value;
use bela_native::free_groups::{FreeGroupValue, FreeWordValue};

use super::convert::{self, PyObj};

static BASE: pyo3::sync::PyOnceLock<Py<PyType>> = pyo3::sync::PyOnceLock::new();
static MODULE: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();
static NATIVE_HASH_SLOT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// Capture the native slot during extension registration, before user
/// code can monkey-patch Base or Symbol. Reading its *current* slot later
/// would wrongly admit Python callbacks installed on both types.
pub(super) fn initialize(py: Python<'_>) {
    let slot = unsafe {
        pyo3::ffi::PyType_GetSlot(
            py.get_type::<crate::PyExpr>().as_type_ptr(),
            pyo3::ffi::Py_tp_hash,
        )
    };
    let _ = NATIVE_HASH_SLOT.set(slot as usize);
}

#[pyfunction]
pub(super) fn _free_group_init(cls: &Bound<'_, PyType>) {
    BASE.get_or_init(cls.py(), || cls.clone().unbind());
}

pub(super) fn raw(obj: Bound<'_, PyAny>) -> Value {
    Value::Foreign(Arc::new(PyObj(obj.unbind())))
}

pub(super) fn module(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    if let Some(module) = MODULE.get(py) {
        return Ok(module.bind(py).clone());
    }
    let imported = py.import("sympy_bela.combinatorics.free_groups")?;
    Ok(MODULE
        .get_or_init(py, || imported.unbind())
        .bind(py)
        .clone())
}

fn base(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    if BASE.get(py).is_none() {
        module(py)?;
    }
    BASE.get(py).map(|cls| cls.bind(py).clone()).ok_or_else(|| {
        pyo3::exceptions::PyRuntimeError::new_err("free-group class not initialized")
    })
}

pub(super) fn wrap<'py>(
    py: Python<'py>,
    cls: Option<&Value>,
    data: Arc<FreeGroupValue>,
) -> PyResult<Bound<'py, PyAny>> {
    wrap_impl(py, cls, data, true)
}

fn wrap_impl<'py>(
    py: Python<'py>,
    cls: Option<&Value>,
    data: Arc<FreeGroupValue>,
    lookup: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let module = module(py)?;
    if lookup {
        let cache = module.getattr(pyo3::intern!(py, "_free_group_cache"))?;
        let cached = if let Ok(cache) = cache.cast_exact::<PyDict>() {
            cache.get_item(data.hash)?
        } else {
            Some(cache.call_method1(pyo3::intern!(py, "get"), (data.hash,))?)
        };
        // The cache is keyed by a hash: a group on other symbols whose
        // hash collides is not this group.
        if let Some(cached) = cached
            && !cached.is_none()
            && cached
                .getattr(pyo3::intern!(py, "symbols"))
                .and_then(|kept| kept.eq(convert::to_py(py, data.symbols.clone(), None)?))
                .unwrap_or(false)
        {
            return Ok(cached);
        }
    }
    let cls = match cls {
        None | Some(Value::Class(_)) => base(py)?.into_any(),
        Some(cls) => convert::to_py(py, cls.clone(), None)?,
    };
    let builtins = py.import("builtins")?;
    let obj = builtins
        .getattr("object")?
        .call_method1("__new__", (&cls,))?;
    obj.setattr("_hash", data.hash)?;
    obj.setattr("_rank", data.rank())?;
    let attrs = PyDict::new(py);
    attrs.set_item("group", &obj)?;
    // Public runtime types use the SymPy facade namespace, just as the
    // registered base class does (the implementation module is bela).
    let module_name = module.getattr("__name__")?;
    if let Ok(name) = module_name.extract::<String>() {
        let name = name
            .strip_prefix("sympy_bela.")
            .map(|suffix| format!("sympy.{suffix}"))
            .unwrap_or(name);
        attrs.set_item("__module__", name)?;
    } else {
        attrs.set_item("__module__", module_name)?;
    }
    let bases = PyTuple::new(py, [module.getattr("FreeGroupElement")?])?;
    obj.setattr(
        "dtype",
        builtins
            .getattr("type")?
            .call1(("FreeGroupElement", bases, attrs))?,
    )?;
    obj.setattr("symbols", convert::to_py(py, data.symbols.clone(), None)?)?;
    let generators = obj.call_method0("_generators")?;
    obj.setattr("generators", &generators)?;
    obj.setattr(
        "_gens_set",
        builtins
            .getattr("set")?
            .call1((obj.getattr("generators")?,))?,
    )?;
    let symbol_class = module.getattr("Symbol")?;
    let symbols = obj.getattr("symbols")?;
    let generators = obj.getattr("generators")?;
    for (symbol, generator) in symbols.try_iter()?.zip(generators.try_iter()?) {
        let symbol = symbol?;
        if symbol.is_instance(&symbol_class)? {
            let name = symbol
                .getattr("name")?
                .cast_into::<pyo3::types::PyString>()?;
            if obj.hasattr(name.clone())? {
                obj.setattr(name, generator?)?;
            }
        }
    }
    // Runtime callbacks may have replaced the module's cache meanwhile.
    module
        .getattr("_free_group_cache")?
        .set_item(data.hash, &obj)?;
    Ok(obj)
}

fn word_with_parent<'py>(
    py: Python<'py>,
    word: &FreeWordValue,
    group: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let array = convert::to_py(py, Value::Tuple(word.array_form.clone()), None)?;
    group.getattr("dtype")?.call1((array,))
}

pub(super) fn word<'py>(py: Python<'py>, word: Arc<FreeWordValue>) -> PyResult<Bound<'py, PyAny>> {
    let group = wrap(py, None, word.group.clone())?;
    if let Some(index) = word.generator_index {
        let generators = group.getattr("generators")?;
        if word.group.alias_index("generators") == Some(index) {
            return Ok(generators);
        }
        if generators.cast_exact::<PyTuple>().is_ok() {
            return generators.get_item(index);
        }
    }
    word_with_parent(py, &word, &group)
}

/// Serialize an existing runtime word for the C-adapter test bridge.
/// Recursive fields use the same transport as all other C values.
pub(super) fn freeze_word(obj: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
    let py = obj.py();
    let module = module(py)?;
    if !obj.is_instance(&module.getattr("FreeGroupElement")?)? {
        return Ok(None);
    }
    let parent = obj.getattr("group")?;
    let source_symbols = parent.getattr("symbols")?;
    if source_symbols.cast_exact::<PyTuple>().is_err() {
        // Aliases can point symbols back at this same word. Reject the
        // modified metadata before recursive transport, not afterwards.
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "no C value for modified group symbols",
        ));
    }
    let symbols = super::as_c::to_c_value(&source_symbols)?;
    let Value::Tuple(symbol_items) = &symbols else {
        return Err(pyo3::exceptions::PyTypeError::new_err(
            "no C value for modified group symbols",
        ));
    };
    let group = Arc::new(FreeGroupValue {
        symbols: symbols.clone(),
        symbol_items: symbol_items.clone(),
        hash: parent.hash()? as i64,
    });
    let array_form = obj
        .cast::<PyTuple>()?
        .iter()
        .map(|item| super::as_c::to_c_value(&item))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(Some(bela_native::free_groups::WORD.value(Arc::new(
        FreeWordValue {
            group,
            generator_index: None,
            array_form,
        },
    ))))
}

#[pyfunction]
pub(super) fn _free_group_generators<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let value = super::with_ctx(py, |ctx| {
        bela_native::ops::free_groups::runtime_generators(ctx, raw(obj.clone()))
    })?;
    convert::to_py(py, value, None)
}

/// Encode symbolic generator references as the word engine's indices.
/// This is representation conversion, not word algebra.
#[pyfunction]
pub(super) fn _free_group_word<'py>(
    obj: &Bound<'py, PyAny>,
    word: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let symbols = obj.getattr("symbols")?;
    let values = symbols
        .try_iter()?
        .map(|s| s.map(raw))
        .collect::<PyResult<Vec<_>>>()?;
    let data = FreeGroupValue {
        symbols: raw(symbols),
        symbol_items: values,
        hash: 0,
    };
    let index = convert::to_py(py, data.index_items(), None)?;
    let result = pyo3::types::PyList::empty(py);
    for syllable in word.try_iter()? {
        let (symbol, exponent): (Bound<'_, PyAny>, Bound<'_, PyAny>) = syllable?.extract()?;
        result.append((index.get_item(symbol)?, exponent))?;
    }
    Ok(result.into_any())
}

/// Cache lookup for the descriptor's canonical None/one-Symbol shapes. All
/// hashing math is the engine's; the adapter reads runtime slots/dicts.
/// A miss creates from that same prepared data, avoiding a second lookup
/// (dictionary key comparisons may themselves run runtime callbacks).
pub(super) fn symbol_constructor(
    cls: &Bound<'_, PyAny>,
    symbol: &Bound<'_, PyAny>,
) -> Option<PyResult<Py<PyAny>>> {
    use pyo3::ffi;
    let py = cls.py();
    if !cls.is(BASE.get(py)?.bind(py)) || !cls.get_type().is(py.get_type::<PyType>()) {
        return None;
    }
    if symbol.is_none() {
        return prepared_constructor(cls, None);
    }
    let symbol_type = symbol.get_type();
    if !symbol_type.is(&crate::core::classes::symbol(py).ok()?) {
        return None;
    }
    if !matches!(
        symbol.cast::<crate::PyExpr>().ok()?.get().inner.node(),
        bela_core::Node::Symbol(_)
    ) {
        return None;
    }
    // Only the immutable native Symbol hash and ordinary object truth:
    // monkey-patched Python slots must use the kernel and its callbacks.
    let pure_slots = unsafe {
        ffi::PyType_GetSlot(symbol_type.as_type_ptr(), ffi::Py_nb_bool).is_null()
            && ffi::PyType_GetSlot(symbol_type.as_type_ptr(), ffi::Py_sq_length).is_null()
            && ffi::PyType_GetSlot(symbol_type.as_type_ptr(), ffi::Py_mp_length).is_null()
            && ffi::PyType_GetSlot(symbol_type.as_type_ptr(), ffi::Py_tp_hash) as usize
                == *NATIVE_HASH_SLOT.get()?
    };
    if !pure_slots {
        return None;
    }
    let module = module(py).ok()?;
    let expression = crate::core::classes::expr(py).ok()?;
    if !expression.get_type().is(py.get_type::<PyType>())
        || !module
            .dict()
            .get_item(pyo3::intern!(py, "Expr"))
            .ok()??
            .is(&expression)
        || !symbol.is_instance(&expression).ok()?
    {
        return None;
    }
    prepared_constructor(cls, Some(symbol))
}

fn prepared_constructor(
    cls: &Bound<'_, PyAny>,
    symbol: Option<&Bound<'_, PyAny>>,
) -> Option<PyResult<Py<PyAny>>> {
    let py = cls.py();
    let module = module(py).ok()?;
    let cache_obj = module
        .dict()
        .get_item(pyo3::intern!(py, "_free_group_cache"))
        .ok()??;
    let cache = cache_obj.cast_exact::<PyDict>().ok()?;
    let name = cls
        .getattr(pyo3::intern!(py, "__name__"))
        .ok()?
        .cast_into_exact::<pyo3::types::PyString>()
        .ok()?;
    Some((|| {
        let symbol_hash = symbol.map(|symbol| symbol.hash()).transpose()?;
        let hashes = [symbol_hash.unwrap_or(0) as i64];
        let key = bela_native::free_groups::cache_key(
            name.hash()? as i64,
            if symbol.is_some() { &hashes } else { &[] },
        );
        if let Some(cached) = cache.get_item(key)?
            && !cached.is_none()
        {
            return Ok(cached.unbind());
        }
        let data = match symbol {
            Some(symbol) => FreeGroupValue::single_symbol(raw(symbol.clone()), key),
            None => FreeGroupValue::empty(key),
        };
        wrap_impl(py, Some(&raw(cls.clone())), data, false).map(Bound::unbind)
    })())
}

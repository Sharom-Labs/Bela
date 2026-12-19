//! Live Python mapping views over native storage, not dictionary snapshots.
use super::host::PyHost;
use pyo3::{
    prelude::*,
    types::{PyDict, PyList, PyTuple},
};
use bela_native::{
    Value,
    shared_map::{self, State},
};
#[pyclass(name = "_SharedMap", module = "sympy_bela._sympy_bela", weakref)]
pub(crate) struct Mapping {
    pub state: State,
}
struct ExpressionKey {
    hash: usize,
    eq: Py<PyAny>,
}
static EXPR_KEY: pyo3::sync::PyOnceLock<ExpressionKey> = pyo3::sync::PyOnceLock::new();
pub(super) fn initialize(py: Python<'_>) -> PyResult<()> {
    let ty = py.get_type::<crate::PyExpr>();
    let hash =
        unsafe { pyo3::ffi::PyType_GetSlot(ty.as_type_ptr(), pyo3::ffi::Py_tp_hash) } as usize;
    EXPR_KEY.get_or_init(py, || ExpressionKey {
        hash,
        eq: ty
            .getattr("__eq__")
            .expect("native expression equality")
            .unbind(),
    });
    Ok(())
}
pub(super) fn portable_expression_key(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let ty = value.get_type();
    let Some(default) = EXPR_KEY.get(value.py()) else {
        return Ok(false);
    };
    let hash =
        unsafe { pyo3::ffi::PyType_GetSlot(ty.as_type_ptr(), pyo3::ffi::Py_tp_hash) } as usize;
    Ok(hash == default.hash && ty.getattr("__eq__")?.is(default.eq.bind(value.py())))
}
// Snapshotting a matrix value is broader than admitting it as a portable
// mapping key. MatrixBase has its own legitimate default equality method.
static MATRIX_SNAPSHOT: pyo3::sync::PyOnceLock<Vec<(Py<PyAny>, ExpressionKey)>> =
    pyo3::sync::PyOnceLock::new();
pub(crate) fn initialize_matrix_snapshot(py: Python<'_>) -> PyResult<()> {
    MATRIX_SNAPSHOT.get_or_try_init(py, || {
        let module = py.import("sympy_bela.matrices.immutable")?;
        ["ImmutableDenseMatrix", "ImmutableSparseMatrix"]
            .iter()
            .map(|name| {
                let cls = module.getattr(*name)?.cast_into::<pyo3::types::PyType>()?;
                let hash =
                    unsafe { pyo3::ffi::PyType_GetSlot(cls.as_type_ptr(), pyo3::ffi::Py_tp_hash) }
                        as usize;
                let eq = cls.getattr("__eq__")?.unbind();
                Ok((cls.into_any().unbind(), ExpressionKey { hash, eq }))
            })
            .collect::<PyResult<Vec<_>>>()
    })?;
    Ok(())
}
pub(super) fn portable_snapshot_expression(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    if portable_expression_key(value)? {
        return Ok(true);
    }
    let py = value.py();
    let ty = value.get_type();
    let hash =
        unsafe { pyo3::ffi::PyType_GetSlot(ty.as_type_ptr(), pyo3::ffi::Py_tp_hash) } as usize;
    if let Some(defaults) = MATRIX_SNAPSHOT.get(py) {
        for (cls, key) in defaults {
            if value.is_instance(cls.bind(py))?
                && hash == key.hash
                && ty.getattr("__eq__")?.is(key.eq.bind(py))
            {
                return Ok(true);
            }
        }
    }
    Ok(library_member(&ty, "__eq__")? && library_member(&ty, "__hash__")?)
}
/// Whether the `name` slot `ty` resolves is the library's own: a function
/// defined in a `bela` module (such as `Set.__eq__`, which compares
/// `Reals` as `Interval(-oo, oo)`) or a native expression slot. A user
/// subclass's method or a runtime replacement (a lambda, `object.__hash__`)
/// is not, and C cannot encode it.
fn library_member(ty: &Bound<'_, pyo3::types::PyType>, name: &str) -> PyResult<bool> {
    let py = ty.py();
    for cls in ty.mro().iter() {
        let dict = cls.getattr(pyo3::intern!(py, "__dict__"))?;
        if !dict.contains(name)? {
            continue;
        }
        let member = dict.get_item(name)?;
        // `__hash__ = None` (unhashable) is no custom hash.
        if member.is_none() {
            return Ok(true);
        }
        if let Ok(objclass) = member.getattr(pyo3::intern!(py, "__objclass__")) {
            let base = py.get_type::<crate::PyExpr>();
            return Ok(objclass
                .cast::<pyo3::types::PyType>()
                .is_ok_and(|c| c.is_subclass(&base).unwrap_or(false)));
        }
        if !member.is_instance_of::<pyo3::types::PyFunction>() {
            return Ok(false);
        }
        let module = member.getattr(pyo3::intern!(py, "__module__"))?;
        let module = module.extract::<String>().unwrap_or_default();
        return Ok(module == "sympy_bela" || module.starts_with("sympy_bela."));
    }
    Ok(false)
}
fn key(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    if let Ok(text) = value.cast_exact::<pyo3::types::PyString>() {
        return Ok(match text.to_str() {
            Ok(s) => Value::str(s),
            Err(_) => super::free_groups::raw(value.clone()),
        });
    }

    // Runtime hash/equality overrides (and NaN identity) cannot be replaced
    // by the mathematical projection of an expression or primitive scalar.
    if let Ok(f) = value.cast::<pyo3::types::PyFloat>()
        && f.value().is_nan()
    {
        return Ok(super::free_groups::raw(value.clone()));
    }
    if value.is_instance_of::<crate::PyExpr>() && !portable_expression_key(value)? {
        return Ok(super::free_groups::raw(value.clone()));
    }
    for name in ["__hash__", "__eq__"] {
        if let Ok(slot) = value.get_type().getattr(name) {
            let slot_type = slot.get_type().name()?.to_string();
            if slot.is_none()
                || ![
                    "wrapper_descriptor",
                    "method_descriptor",
                    "builtin_function_or_method",
                    "native_method",
                ]
                .contains(&slot_type.as_str())
            {
                return Ok(super::free_groups::raw(value.clone()));
            }
        }
    }
    if let Ok(tuple) = value.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(
            tuple.iter().map(|v| key(&v)).collect::<PyResult<_>>()?,
        ));
    }
    super::to_value(value)
}
fn encode(value: &Bound<'_, PyAny>) -> PyResult<Value> {
    if let Ok(text) = value.cast_exact::<pyo3::types::PyString>() {
        return Ok(match text.to_str() {
            Ok(s) => Value::str(s),
            Err(_) => super::free_groups::raw(value.clone()),
        });
    }
    if value.is_instance_of::<Mapping>()
        || value.is_instance_of::<super::record::Record>()
        || value.is_instance_of::<crate::combinatorics::coset_table::PyCosetTable>()
    {
        if let Some(shared) = super::shared::extract(value)? {
            return Ok(Value::Shared(shared));
        }
    }
    // Mutable runtime values retain their identity and liveness. Immutable
    // scalar/tuple data additionally has a C-readable native representation.
    if let Ok(tuple) = value.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(
            tuple.iter().map(|v| encode(&v)).collect::<PyResult<_>>()?,
        ));
    }
    if value.is_instance_of::<PyList>()
        || value.is_instance_of::<PyDict>()
        || value.is_instance_of::<pyo3::types::PySet>()
    {
        return Ok(super::free_groups::raw(value.clone()));
    }
    super::to_value(value)
}
pub(super) fn set(state: &State, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    shared_map::set_with_origin(
        &PyHost::new(key.py()),
        state,
        self::key(key)?,
        encode(value)?,
        Some(super::free_groups::raw(key.clone())),
        Some(super::free_groups::raw(value.clone())),
    )
    .map_err(|e| super::error(key.py(), e))
}
fn runtime_items(py: Python<'_>, s: &State) -> PyResult<Vec<(Value, Value)>> {
    shared_map::runtime_items(s).map_err(|e| super::error(py, e))
}
fn dictionary<'py>(py: Python<'py>, s: &State) -> PyResult<Bound<'py, PyDict>> {
    let items = runtime_items(py, s)?;
    let d = PyDict::new(py);
    for (k, v) in items {
        d.set_item(
            super::value_to_py(py, k, None)?,
            super::value_to_py(py, v, None)?,
        )?;
    }
    Ok(d)
}
#[pymethods]
impl Mapping {
    #[new]
    fn new() -> Self {
        Self {
            state: shared_map::new(),
        }
    }
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        shared_map::len(&self.state).map_err(|e| super::error(py, e))
    }
    fn __contains__(&self, key: &Bound<'_, PyAny>) -> PyResult<bool> {
        shared_map::get(&PyHost::new(key.py()), &self.state, &self::key(key)?)
            .map(|v| v.is_some())
            .map_err(|e| super::error(key.py(), e))
    }
    fn __getitem__<'py>(&self, key: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = key.py();
        let value = shared_map::get_runtime(&PyHost::new(py), &self.state, &self::key(key)?)
            .map_err(|e| super::error(py, e))?
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(key.clone().unbind()))?;
        super::value_to_py(py, value, None)
    }
    fn __setitem__(&self, key: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        set(&self.state, key, value)
    }
    fn __delitem__(&self, key: &Bound<'_, PyAny>) -> PyResult<()> {
        let removed = shared_map::remove(&PyHost::new(key.py()), &self.state, &self::key(key)?)
            .map_err(|e| super::error(key.py(), e))?;
        if removed.is_none() {
            return Err(pyo3::exceptions::PyKeyError::new_err(key.clone().unbind()));
        }
        Ok(())
    }
    fn __iter__(&self, py: Python<'_>) -> PyResult<Iterator> {
        Ok(Iterator {
            state: Some(self.state.clone()),
            version: shared_map::iteration(&self.state).map_err(|e| super::error(py, e))?,
            index: 0,
        })
    }
    fn __repr__(slf: PyRef<'_, Self>) -> PyResult<String> {
        let py = slf.py();
        let ptr = slf.as_ptr();
        // Generic runtime repr recursion protection, never held over a mutex.
        let entered = unsafe { pyo3::ffi::Py_ReprEnter(ptr) };
        if entered > 0 {
            return Ok("{...}".into());
        }
        if entered < 0 {
            return Err(PyErr::fetch(py));
        }
        struct Leave(*mut pyo3::ffi::PyObject);
        impl Drop for Leave {
            fn drop(&mut self) {
                unsafe { pyo3::ffi::Py_ReprLeave(self.0) }
            }
        }
        let _leave = Leave(ptr);
        dictionary(py, &slf.state)?.repr()?.extract()
    }
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = other.py();
        let value = if let Ok(other) = other.cast::<Self>() {
            dictionary(py, &other.borrow().state)?.into_any()
        } else {
            other.clone()
        };
        dictionary(py, &self.state)?.eq(value)
    }
    fn __hash__(&self) -> PyResult<isize> {
        Err(pyo3::exceptions::PyTypeError::new_err(
            "unhashable type: '_SharedMap'",
        ))
    }
    #[pyo3(signature=(key,default=None))]
    fn get<'py>(
        &self,
        key: &Bound<'py, PyAny>,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = key.py();
        match shared_map::get_runtime(&PyHost::new(py), &self.state, &self::key(key)?)
            .map_err(|e| super::error(py, e))?
        {
            Some(v) => super::value_to_py(py, v, None),
            None => Ok(default.unwrap_or_else(|| py.None().into_bound(py))),
        }
    }
    fn keys<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        slf.py()
            .import("collections.abc")?
            .getattr("KeysView")?
            .call1((slf,))
    }
    fn values<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        slf.py()
            .import("collections.abc")?
            .getattr("ValuesView")?
            .call1((slf,))
    }
    fn items<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        slf.py()
            .import("collections.abc")?
            .getattr("ItemsView")?
            .call1((slf,))
    }
    fn copy<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        dictionary(py, &self.state)
    }
    fn clear(&self, py: Python<'_>) -> PyResult<()> {
        shared_map::clear(&self.state).map_err(|e| super::error(py, e))
    }
    fn update(&self, other: &Bound<'_, PyAny>) -> PyResult<()> {
        let d = other
            .py()
            .get_type::<PyDict>()
            .call1((other,))?
            .cast_into::<PyDict>()?;
        for (k, v) in d.iter() {
            set(&self.state, &k, &v)?;
        }
        Ok(())
    }
    #[pyo3(signature=(key,default=None))]
    fn setdefault<'py>(
        &self,
        key: &Bound<'py, PyAny>,
        default: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if self.__contains__(key)? {
            return self.__getitem__(key);
        }
        let default = default.unwrap_or_else(|| key.py().None().into_bound(key.py()));
        set(&self.state, key, &default)?;
        Ok(default)
    }
    fn pop<'py>(&self, key: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let value = self.__getitem__(key)?;
        self.__delitem__(key)?;
        Ok(value)
    }
}

#[pyclass(name = "_SharedMapIterator", module = "sympy_bela._sympy_bela")]
pub(crate) struct Iterator {
    state: Option<State>,
    version: (u64, usize),
    index: usize,
}
#[pymethods]
impl Iterator {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let Some(state) = self.state.as_ref() else {
            return Ok(None);
        };
        let value = shared_map::iteration_key(state, self.version, self.index)
            .map_err(|e| super::error(py, e))?;
        if let Some(value) = value {
            self.index += 1;
            Ok(Some(super::value_to_py(py, value, None)?))
        } else {
            self.state = None;
            Ok(None)
        }
    }
}

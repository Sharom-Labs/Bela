//! Mechanical array storage codecs and callback/operation forwarding.
use crate::{Out, ctx};
use bela_core::Expr;
use bela_tensor::array as ar;
use bela_tensor::array::Array;
use bela_tensor::array::Storage;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
fn value(s: impl ToString) -> PyErr {
    PyValueError::new_err(s.to_string())
}
#[pyclass]
#[derive(Clone)]
struct ArrayStorage {
    record: ar::storage_record::StorageRecord<bela_native::Value>,
}
impl std::ops::Deref for ArrayStorage {
    type Target = ar::storage_record::StorageRecord<bela_native::Value>;
    fn deref(&self) -> &Self::Target {
        &self.record
    }
}
impl std::ops::DerefMut for ArrayStorage {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.record
    }
}
/// Mechanical snapshot codec, including mutable rank-zero storage that `read`
/// deliberately rejects for indexed access.
pub(crate) fn native_snapshot(obj: &Bound<'_, PyAny>) -> PyResult<Option<ar::snapshot::Snapshot>> {
    let py = obj.py();
    // The private storage wrapper is a mechanical view of an engine record.
    // Shared constructor kernels can capture it without guessing attributes
    // or restricting the owner's Python class to NDimArray.
    if let Ok(storage) = obj.extract::<PyRef<'_, ArrayStorage>>() {
        use ar::snapshot::{Class, Snapshot};
        return Ok(Some(Snapshot {
            array: storage.a.clone(),
            order: storage.order.clone(),
            class: if matches!(storage.a.storage, Storage::Sparse(_)) {
                Class::MutableSparse
            } else {
                Class::MutableDense
            },
            valueless: storage.valueless,
        }));
    }
    if !obj.is_instance(
        &py.import("sympy_bela.tensor.array.ndim_array")?
            .getattr("NDimArray")?,
    )? {
        return Ok(None);
    }
    let storage = obj.getattr("_array_storage")?;
    let storage = storage.extract::<PyRef<'_, ArrayStorage>>()?;
    let immutable = obj.is_instance(
        &py.import("sympy_bela.tensor.array.immutable_ndim_array")?
            .getattr("ImmutableNDimArray")?,
    )?;
    use ar::snapshot::Class;
    let class = match (matches!(storage.a.storage, Storage::Sparse(_)), immutable) {
        (false, true) => Class::ImmutableDense,
        (true, true) => Class::ImmutableSparse,
        (false, false) => Class::MutableDense,
        (true, false) => Class::MutableSparse,
    };
    let order = match &storage.a.storage {
        Storage::Sparse(values) => storage
            .order
            .iter()
            .copied()
            .filter(|i| values.contains_key(i))
            .collect(),
        Storage::Dense(_) => vec![],
    };
    ar::snapshot::Snapshot::checked(storage.a.clone(), order, class, storage.valueless)
        .map(Some)
        .map_err(crate::err)
}

/// Box validated fields without rerunning an array constructor's mathematics.
/// Actual subclass constructors remain runtime callbacks, not this codec.
pub(crate) fn native_from_snapshot<'py>(
    py: Python<'py>,
    snapshot: &ar::snapshot::Snapshot,
    raw: &std::collections::BTreeMap<usize, bela_native::Value>,
    class: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let default = py
        .import("sympy_bela.tensor.array")?
        .getattr(snapshot.class.name())?;
    let cls = class.unwrap_or(&default);
    let storage = Py::new(
        py,
        ArrayStorage {
            record: ar::storage_record::StorageRecord {
                order: snapshot.order.clone(),
                a: snapshot.array.clone(),
                valueless: snapshot.valueless,
                raw: raw.clone(),
            },
        },
    )?;
    let object = if snapshot.class.mutable() {
        py.import("builtins")?
            .getattr("object")?
            .getattr("__new__")?
            .call1((cls,))?
    } else {
        let data = match &snapshot.array.storage {
            Storage::Dense(values) => {
                Out(ctx().tuple(values).map_err(crate::err)?).into_pyobject(py)?
            }
            Storage::Sparse(values) => {
                let pairs = snapshot
                    .order
                    .iter()
                    .map(|index| {
                        (
                            ctx().integer(num_bigint::BigInt::from(*index)),
                            values[index].clone(),
                        )
                    })
                    .collect();
                let expression = ar::expr::dict(ctx(), pairs).map_err(crate::err)?;
                let core = py.import("sympy_bela.core")?;
                let mut args = vec![core.getattr("Dict")?];
                for pair in expression.args() {
                    args.push(Out(pair.clone()).into_pyobject(py)?);
                }
                core.getattr("Basic")?
                    .call_method1("__new__", PyTuple::new(py, args)?)?
            }
        };
        let shape = py
            .import("sympy_bela.core")?
            .getattr("Tuple")?
            .call1(PyTuple::new(py, &snapshot.array.shape)?)?;
        py.import("sympy_bela.core")?
            .getattr("Basic")?
            .getattr("__new__")?
            .call1((cls, data, shape))?
    };
    object.setattr("_array_storage", storage)?;
    Ok(object)
}

/// Box engine-owned packed arrays/held derivatives without invoking their
/// mathematical constructors. Host-owned subclass expressions use their own
/// existing instance protocol instead.
pub(crate) fn native_expression<'py>(
    py: Python<'py>,
    e: &Expr,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if ar::expr::is_native(e) {
        let snapshot = ar::snapshot::Snapshot::from_packed(e).map_err(crate::err)?;
        return native_from_snapshot(py, &snapshot, &Default::default(), None).map(Some);
    }
    if ar::expr::is_native_dict(e) {
        // An engine-built `Dict` (a Fourier coefficient map, a dimension
        // system's dependencies) boxes as the Python `Dict` class.
        let core = py.import("sympy_bela.core")?;
        let mut items = Vec::with_capacity(e.args().len());
        for pair in ar::expr::dict_ordered_pairs(e) {
            items.push(Out(pair.clone()).into_pyobject(py)?);
        }
        return Ok(Some(core.getattr("Dict")?.call1(PyTuple::new(py, items)?)?));
    }
    if ar::deferred::is_native(e) {
        let class = py
            .import("sympy_bela.tensor.array.array_derivatives")?
            .getattr("ArrayDerivative")?;
        // A C snapshot's array nodes box as actual Python array instances.
        // Keep the held node's children in that same canonical representation:
        // rebuilding from .args must not compare a native snapshot class ID
        // against its Python class ID. This is graph encoding, not evaluation.
        let expression = Out(e.args()[0].clone()).into_pyobject(py)?;
        let mut owners = vec![expression.clone()];
        let mut counts = Vec::new();
        for pair in &e.args()[1..] {
            let variable = Out(pair.args()[0].clone()).into_pyobject(py)?;
            counts.push((crate::require(&variable)?, pair.args()[1].clone()));
            owners.push(variable);
        }
        let canonical =
            ar::deferred::new(ctx(), crate::require(&expression)?, &counts).map_err(crate::err)?;
        let result = crate::wrappers::new_instance(
            py,
            class.cast::<pyo3::types::PyType>()?,
            canonical.clone(),
        )?;
        crate::wrappers::keep_args(py, &result, &canonical)?;
        crate::wrappers::remember(&result);
        return Ok(Some(result));
    }
    Ok(None)
}

pub(crate) fn native_raw_cells(
    obj: &Bound<'_, PyAny>,
) -> PyResult<std::collections::BTreeMap<usize, bela_native::Value>> {
    if let Ok(storage) = obj.extract::<PyRef<'_, ArrayStorage>>() {
        return Ok(storage.raw.clone());
    }
    let storage = obj.getattr("_array_storage")?;
    Ok(storage.extract::<PyRef<'_, ArrayStorage>>()?.raw.clone())
}

fn get(a: &Array, i: usize) -> Expr {
    match &a.storage {
        Storage::Dense(v) => v[i].clone(),
        Storage::Sparse(v) => v.get(&i).cloned().unwrap_or_else(|| ctx().zero()),
    }
}
fn read_structure(obj: &Bound<'_, PyAny>) -> PyResult<Array> {
    let s = obj.getattr("_array_storage")?;
    let s = s.extract::<PyRef<'_, ArrayStorage>>()?;
    if s.valueless {
        return Err(value("Index not valid with an empty array"));
    }
    Ok(s.a.clone())
}
#[pyfunction]
#[pyo3(signature=(obj, sh=None, sparse=false, immutable=false))]
fn _array_storage(
    obj: &Bound<'_, PyAny>,
    sh: Option<&Bound<'_, PyAny>>,
    sparse: bool,
    immutable: bool,
) -> PyResult<ArrayStorage> {
    let op = bela_native::find("_slim_te1_array_storage").expect("shared storage codec");
    let mut values = vec![crate::native::convert::argument(op, obj)?];
    values.push(
        sh.map(|v| crate::native::convert::argument(op, v))
            .transpose()?
            .unwrap_or(bela_native::Value::None),
    );
    values.extend([
        bela_native::Value::Bool(sparse),
        bela_native::Value::Bool(immutable),
    ]);
    let result = crate::native::with_ctx(obj.py(), |ctx| {
        op.run(
            ctx,
            &bela_native::bind(op, values, Vec::<(String, bela_native::Value)>::new())?,
        )
    })?;
    let Some(value) = bela_native_tensor_support::ARRAY.get(&result) else {
        unreachable!("array storage codec result")
    };
    Ok(ArrayStorage {
        record: bela_native::arrays::mutable::record(&value),
    })
}
impl ArrayStorage {
    fn cell_py<'py>(
        &self,
        py: Python<'py>,
        index: usize,
        expression: &Expr,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.raw.get(&index) {
            Some(value) => crate::native::convert::to_py(py, value.clone(), None),
            None => Out(expression.clone()).into_pyobject(py),
        }
    }
}

#[pymethods]
impl ArrayStorage {
    // A mechanical write into the engine record. Selection, coercion and
    // shape validation have already run in the shared operation.
    fn _assign(slf: &Bound<'_, Self>, ids: Vec<usize>, values: &Bound<'_, PyAny>) -> PyResult<()> {
        let values = values
            .try_iter()?
            .map(|v| crate::require(&v?))
            .collect::<PyResult<Vec<_>>>()?;
        let removed = {
            let mut storage = slf.borrow_mut();
            storage.record.assign(ctx(), ids, values)
        };
        drop(removed);
        Ok(())
    }
    #[getter]
    fn shape(&self) -> Vec<usize> {
        self.a.shape.clone()
    }
    fn __len__(&self) -> PyResult<usize> {
        if self.valueless {
            return Ok(0);
        }
        ar::size(&self.a.shape).map_err(value)
    }
    fn data<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match &self.a.storage {
            Storage::Dense(v) => Ok(PyTuple::new(
                py,
                v.iter()
                    .enumerate()
                    .map(|(i, e)| self.cell_py(py, i, e))
                    .collect::<PyResult<Vec<_>>>()?,
            )?
            .into_any()),
            Storage::Sparse(v) => {
                let d = PyDict::new(py);
                for i in &self.order {
                    if let Some(e) = v.get(i) {
                        d.set_item(i, self.cell_py(py, *i, e)?)?;
                    }
                }
                Ok(d.into_any())
            }
        }
    }
}
/// Compatibility names retain callers, but not a second functional policy.
fn functional_array_call(
    py: Python<'_>,
    name: &str,
    obj: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let (mut values, keywords) = crate::native::values(args, kwargs)?;
    values.insert(0, crate::native::to_value(obj)?);
    let operation = bela_native::find(name).expect("shared array operation");
    let result = crate::native::with_ctx(py, |ctx| {
        let bound = bela_native::bind(operation, values, keywords)?;
        operation.run(ctx, &bound)
    })?;
    Ok(crate::native::value_to_py(py, result, None)?.unbind())
}
#[pyfunction]
fn _array_list(py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    functional_array_call(py, "NDimArray.tolist", obj, &PyTuple::empty(py), None)
}
#[pyfunction]
fn _array_apply(
    py: Python<'_>,
    obj: &Bound<'_, PyAny>,
    f: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    functional_array_call(
        py,
        "NDimArray.applyfunc",
        obj,
        &PyTuple::new(py, [f])?,
        None,
    )
}
#[pyfunction]
fn _array_flat(obj: &Bound<'_, PyAny>) -> PyResult<Vec<Py<PyAny>>> {
    let a = read_structure(obj)?;
    let storage = obj.getattr("_array_storage")?;
    let storage = storage.extract::<PyRef<'_, ArrayStorage>>()?;
    (0..ar::size(&a.shape).map_err(value)?)
        .map(|i| Ok(storage.cell_py(obj.py(), i, &get(&a, i))?.unbind()))
        .collect()
}
#[pyfunction]
fn _array_diff(
    py: Python<'_>,
    obj: &Bound<'_, PyAny>,
    args: &Bound<'_, PyTuple>,
    kw: &Bound<'_, PyDict>,
) -> PyResult<Py<PyAny>> {
    functional_array_call(py, "NDimArray.diff", obj, args, Some(kw))
}
#[pyfunction]
fn _array_simplify(py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    _array_apply(
        py,
        obj,
        &py.import("sympy_bela.sympy")?.getattr("simplify")?,
    )
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ArrayStorage>()?;
    macro_rules! add {($($f:ident),*$(,)?)=>{$(m.add_function(wrap_pyfunction!($f,m)?)?;)*};}
    add!(
        _array_simplify,
        _array_flat,
        _array_diff,
        _array_storage,
        _array_list,
        _array_apply,
    );
    Ok(())
}

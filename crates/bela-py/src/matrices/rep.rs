//! The engine-owned, shared state behind mutable Python matrices.
use crate::attr::AttrExt as _;
use crate::{Out, require};
use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixStorage;
use bela_core::matrix_data::StoredIterator;
use bela_native::shared::Shared;

#[pyclass(name = "DenseRep", module = "sympy_bela._sympy_bela")]
pub(crate) struct DenseRep {
    pub(crate) m: Shared<MatrixStorage>,
}

pub(crate) fn entry(x: &Bound<'_, PyAny>) -> PyResult<Expr> {
    let held = x.is_instance_of::<pyo3::types::PyList>()
        || (x.cast::<crate::PyExpr>().is_err()
            && x.get_attr_opt(pyo3::intern!(x.py(), "is_Matrix"))?
                .is_some_and(|m| m.is_truthy().unwrap_or(false)));
    if held {
        return crate::core::sympify::raw_object::hold(x);
    }
    require(x)
}
impl DenseRep {
    pub(crate) fn from_storage(state: MatrixStorage) -> Self {
        Self {
            m: Shared::new("MutableDenseMatrix", state),
        }
    }
    pub(crate) fn state(&self) -> PyResult<std::sync::MutexGuard<'_, MatrixStorage>> {
        self.m
            .lock()
            .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("shared matrix state poisoned"))
    }
    fn index(&self, k: usize) -> PyResult<usize> {
        if k < self.state()?.data.len() {
            Ok(k)
        } else {
            Err(PyIndexError::new_err("matrix index out of range"))
        }
    }
}
#[pymethods]
impl DenseRep {
    #[new]
    fn new(rows: usize, cols: usize, flat: Vec<Bound<'_, PyAny>>) -> PyResult<Self> {
        let data = flat.iter().map(entry).collect::<PyResult<Vec<Expr>>>()?;
        if data.len() != rows * cols {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "List length should be equal to rows*columns",
            ));
        }
        Ok(Self::from_storage(MatrixStorage::new(
            Matrix::new(rows, cols, data),
            true,
        )))
    }
    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, pyo3::types::PyTuple>> {
        let py = slf.py();
        let r = slf.borrow();
        let (rows, cols, flat) = {
            let m = r.state()?;
            (m.rows, m.cols, m.data.clone())
        };
        // SymPy's ZZ/QQ matrix storage pickles plain numeric payloads,
        // not Basic wrappers (which reject protocols 0 and 1). Keep runtime
        // conversions outside the storage lock, including for large integers.
        let flat = flat
            .into_iter()
            .map(|value| match value.as_number() {
                Some(bela_core::Number::Integer(integer)) => crate::integer_to_py(py, integer),
                Some(bela_core::Number::Rational(rational)) => {
                    let rational = num_rational::BigRational::new(
                        rational.numer().to_big(),
                        rational.denom().to_big(),
                    );
                    Bound::new(py, crate::polys::domains::mpq::Mpq::new(rational))
                        .map(|value| value.into_any())
                }
                _ => Out(value).into_pyobject(py).map(|v| v.into_any()),
            })
            .collect::<PyResult<Vec<_>>>()?;
        let args = (rows, cols, flat).into_pyobject(py)?;
        pyo3::types::PyTuple::new(py, [slf.get_type().into_any(), args.into_any()])
    }
    fn __eq__(&self, o: &Bound<'_, PyAny>) -> PyResult<bool> {
        let Ok(o) = o.cast::<DenseRep>() else {
            return Ok(false);
        };
        let o = o.borrow();
        if self.m.object().is(&o.m.object()) {
            return Ok(true);
        }
        // A total lock order avoids opposite-order alias comparisons without
        // allocating matrix snapshots. No runtime calls occur under a guard.
        let (first, second) = if self.m.object().identity() < o.m.object().identity() {
            (self, &*o)
        } else {
            (&*o, self)
        };
        let a = first.state()?;
        let b = second.state()?;
        Ok(a.rows == b.rows && a.cols == b.cols && a.data == b.data)
    }
    #[getter]
    fn rows(&self) -> PyResult<usize> {
        Ok(self.state()?.rows)
    }
    #[getter]
    fn cols(&self) -> PyResult<usize> {
        Ok(self.state()?.cols)
    }
    #[getter]
    fn entry_domain(&self) -> PyResult<&'static str> {
        use bela_core::matrix_data::EntryDomain;
        Ok(match self.state()?.layout.domain {
            EntryDomain::Integer => "ZZ",
            EntryDomain::Rational => "QQ",
            EntryDomain::Expression => "EXRAW",
        })
    }
    fn flat(&self) -> PyResult<Vec<Out>> {
        Ok(self.state()?.data.iter().cloned().map(Out).collect())
    }
    fn values(&self) -> PyResult<Vec<Out>> {
        let m = self.state()?;
        Ok(m.layout
            .items(&m.matrix)
            .map(|(_, e)| Out(e.clone()))
            .collect())
    }
    fn todok<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        // Snapshot before Python allocation/conversion can run user code or GC.
        let items: Vec<_> = {
            let m = self.state()?;
            m.layout
                .items(&m.matrix)
                .map(|(key, value)| (key, value.clone()))
                .collect()
        };
        let result = pyo3::types::PyDict::new(py);
        for (key, value) in items {
            result.set_item(key, Out(value))?;
        }
        Ok(result)
    }
    fn iter_values(&self) -> PyResult<(&'static str, MatrixEntryIterator)> {
        let m = self.state()?;
        Ok((
            m.layout.domain.iterator_name(),
            MatrixEntryIterator {
                iterator: m.iterator(),
                items: false,
            },
        ))
    }
    fn iter_items(&self) -> PyResult<MatrixEntryIterator> {
        Ok(MatrixEntryIterator {
            iterator: self.state()?.iterator(),
            items: true,
        })
    }
    fn get(&self, k: usize) -> PyResult<Out> {
        let k = self.index(k)?;
        self.state()?
            .data
            .get(k)
            .cloned()
            .map(Out)
            .ok_or_else(|| PyIndexError::new_err("matrix index out of range"))
    }
    fn set(&mut self, k: usize, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let k = self.index(k)?;
        let value = require(v)?;
        self.state()?
            .set_flat(k, value)
            .map_err(|e| PyIndexError::new_err(e.to_string()))
    }
    fn fill(&mut self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = require(v)?;
        self.state()?.fill(value);
        Ok(())
    }
    fn row_del(&mut self, i: usize) -> PyResult<()> {
        let mut m = self.state()?;
        if i >= m.rows {
            return Err(PyIndexError::new_err("row index out of range"));
        }
        m.delete(i, true)
            .map_err(|e| PyIndexError::new_err(e.to_string()))
    }
    fn col_del(&mut self, j: usize) -> PyResult<()> {
        let mut m = self.state()?;
        if j >= m.cols {
            return Err(PyIndexError::new_err("column index out of range"));
        }
        m.delete(j, false)
            .map_err(|e| PyIndexError::new_err(e.to_string()))
    }
    fn row_swap(&mut self, i: usize, j: usize) -> PyResult<()> {
        self.state()?
            .swap_checked(i, j, true)
            .map_err(|e| PyIndexError::new_err(e.to_string()))
    }
    fn col_swap(&mut self, i: usize, j: usize) -> PyResult<()> {
        self.state()?
            .swap_checked(i, j, false)
            .map_err(|e| PyIndexError::new_err(e.to_string()))
    }
    fn reclassified(&self) -> PyResult<DenseRep> {
        Ok(Self::from_storage(self.state()?.reclassified()))
    }
    fn copy(&self) -> PyResult<DenseRep> {
        Ok(Self::from_storage(self.state()?.copied()))
    }
    fn transpose(&self) -> PyResult<DenseRep> {
        Ok(Self::from_storage(self.state()?.transposed()))
    }
}

#[pyclass(name = "_MatrixEntryIterator", module = "sympy_bela._sympy_bela")]
pub(crate) struct MatrixEntryIterator {
    iterator: StoredIterator,
    items: bool,
}
#[pymethods]
impl MatrixEntryIterator {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let Some((key, value)) = self.iterator.next_item().map_err(crate::err)? else {
            return Ok(None);
        };
        Ok(Some(if self.items {
            (key, Out(value)).into_pyobject(py)?.into_any().unbind()
        } else {
            Out(value).into_pyobject(py)?.into_any().unbind()
        }))
    }
}

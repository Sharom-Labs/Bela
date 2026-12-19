//! Runtime metadata views of engine-owned Gray-code state and traversal.
use num_bigint::BigInt;
use pyo3::prelude::*;

/// Python metadata view of shared Gray-code state.
#[pyclass(name = "_GrayState", module = "sympy_bela._sympy_bela")]
pub(crate) struct GrayState {
    pub state: bela_native::ops::slim_cb1_gray::Handle,
    // Retain the runtime result object, not mathematical state. Python's
    // large-int cache identity cannot be reconstructed from a BigInt alone.
    pub rank_cache: Option<Py<PyAny>>,
}
#[pymethods]
impl GrayState {
    #[new]
    #[pyo3(signature = (n, start=None, rank=None))]
    fn new(
        py: Python<'_>,
        n: usize,
        start: Option<String>,
        rank: Option<Py<PyAny>>,
    ) -> PyResult<Self> {
        let cache = if start.is_none() {
            rank.as_ref().map(|v| v.clone_ref(py))
        } else {
            None
        };
        let value = rank
            .as_ref()
            .map(|v| crate::native::to_value(v.bind(py)))
            .transpose()?
            .unwrap_or(bela_native::Value::None);
        let state = crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_cb1_gray::new(c, n, start, &value)
        })?;
        Ok(Self {
            state,
            rank_cache: cache,
        })
    }
    #[getter]
    fn current(&self, py: Python<'_>) -> PyResult<String> {
        let value = bela_native::ops::slim_cb1_gray::query(&self.state, "current")
            .map_err(|e| crate::native::error(py, e))?;
        crate::native::value_to_py(py, value, None)?.extract()
    }
    fn rank(&mut self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        if self.rank_cache.is_none() {
            let value = bela_native::ops::slim_cb1_gray::query(&self.state, "rank")
                .map_err(|e| crate::native::error(py, e))?;
            self.rank_cache = Some(crate::native::value_to_py(py, value, None)?.unbind());
        }
        Ok(self.rank_cache.as_ref().unwrap().clone_ref(py))
    }
    fn skip(&self, py: Python<'_>) -> PyResult<()> {
        bela_native::ops::slim_cb1_gray::query(&self.state, "skip")
            .map_err(|e| crate::native::error(py, e))?;
        Ok(())
    }
}

#[pyclass(name = "_GrayIter", module = "sympy_bela._sympy_bela")]
pub(crate) struct GrayIter {
    pub iterator: bela_native::ops::slim_cb1_gray::IterHandle,
    pub _state_view: Option<Py<GrayState>>,
}
#[pymethods]
impl GrayIter {
    #[new]
    #[pyo3(signature = (state, start=None, rank=None))]
    fn new(
        py: Python<'_>,
        state: Py<GrayState>,
        start: Option<String>,
        rank: Option<BigInt>,
    ) -> PyResult<Self> {
        let handle = state.bind(py).borrow().state.clone();
        let rank = rank.map_or(bela_native::Value::None, |n| {
            bela_native::Value::Int(n.into())
        });
        let iterator = crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_cb1_gray::iterator(c, handle, start, &rank)
        })?;
        Ok(Self {
            iterator,
            _state_view: Some(state),
        })
    }
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&self, py: Python<'_>) -> PyResult<Option<String>> {
        bela_native::ops::slim_cb1_gray::next(&self.iterator)
            .map_err(|e| crate::native::error(py, e))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<GrayState>()?;
    m.add_class::<GrayIter>()?;
    Ok(())
}

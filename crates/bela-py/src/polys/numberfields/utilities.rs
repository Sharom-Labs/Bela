//! Number-field utilities; the iterator shell retains engine-owned iteration.
use pyo3::prelude::*;
use bela_polys::numberfields::utilities::CoeffSearch;

#[pyclass(
    name = "_CoeffSearch",
    module = "sympy_bela._sympy_bela.polys.numberfields.utilities"
)]
pub struct CoeffSearchIter {
    inner: CoeffSearch,
}
#[pymethods]
impl CoeffSearchIter {
    #[new]
    #[pyo3(signature = (m, R))]
    #[allow(non_snake_case)]
    fn py_new(m: usize, R: i64) -> Self {
        Self {
            inner: CoeffSearch::new(m, R),
        }
    }
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&mut self) -> Option<Vec<i64>> {
        self.inner.next()
    }
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<CoeffSearchIter>()?;
    crate::native::add_functions(
        m,
        &[
            "is_int",
            "extract_fundamental_discriminant",
            "supplement_a_subspace",
            "isolate",
        ],
    )
}

//! Sequence iterator carrier; constructor/indexing policy lives in native-calculus.
use super::done;
use crate::{Out, require};
use pyo3::prelude::*;
use bela_series::SeqTerms;

/// The terms of `iter(seq)`, one per `next()`.
#[pyclass(name = "SeqTermsIter", module = "sympy_bela._sympy_bela", unsendable)]
struct PySeqTerms {
    inner: SeqTerms,
}

#[pymethods]
impl PySeqTerms {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self) -> PyResult<Option<Out>> {
        done(self.inner.next_term()).map(|t| t.map(Out))
    }
}

/// `iter(seq)`.
#[pyfunction]
fn seq_iter(e: &Bound<'_, PyAny>) -> PyResult<PySeqTerms> {
    let e = require(e)?;
    done(SeqTerms::iter(&e.context(), &e)).map(|inner| PySeqTerms { inner })
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySeqTerms>()?;
    m.add_function(wrap_pyfunction!(seq_iter, m)?)?;
    crate::native::add_functions(
        m,
        &[
            "seq_per_new",
            "seq_formula_new",
            "recursive_seq_new",
            "seq_add_new",
            "seq_mul_new",
            "seq_raw",
            "seq_gen",
            "seq_interval",
            "seq_start",
            "seq_stop",
            "seq_length",
            "seq_variables",
            "seq_ith_point",
            "seq_getitem",
        ],
    )
}

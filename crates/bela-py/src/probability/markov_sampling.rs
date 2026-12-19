//! Rust iterator behind the thin Python generator. The source's first
//! choice uses Python's seeded stdlib RNG; later draws delegate to the
//! existing finite-RV sampling API (optional backend).
use super::done;
use crate::{Out, ctx, require};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use bela_core::Expr;
#[allow(unused_imports)]
use bela_stats::prelude::*;

#[pyclass(module = "sympy_bela._sympy_bela.stats")]
pub(super) struct MarkovSample {
    process: Expr,
    current: Option<Py<PyAny>>,
    states: Vec<Expr>,
    rows: Vec<Vec<Expr>>,
    densities: Option<Py<PyDict>>,
}

#[pymethods]
impl MarkovSample {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        if self.current.is_none() {
            let (states, rows) = done(ctx().markov_sampling_data(&self.process))?;
            self.states = states;
            self.rows = rows;
            let states = PyList::new(py, self.states.iter().cloned().map(Out))?;
            let choice = py.import("random")?.getattr("choice")?.call1((states,))?;
            self.current = Some(choice.clone().unbind());
            return Ok(Some(choice.unbind()));
        }
        if self.densities.is_none() {
            let rows = PyList::new(
                py,
                self.rows
                    .iter()
                    .map(|row| PyList::new(py, row.iter().cloned().map(Out)))
                    .collect::<PyResult<Vec<_>>>()?,
            )?;
            let densities = PyDict::new(py);
            for state in &self.states {
                let state = Out(state.clone()).into_pyobject(py)?;
                let row = rows.as_any().get_item(&state)?;
                let density = PyDict::new(py);
                for (i, name) in self.states.iter().enumerate() {
                    density.set_item(Out(name.clone()), row.get_item(i)?)?;
                }
                densities.set_item(state, density)?;
            }
            self.densities = Some(densities.unbind());
        }
        let current = self.current.as_ref().unwrap().bind(py);
        let density = self
            .densities
            .as_ref()
            .unwrap()
            .bind(py)
            .get_item(current)?
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(current.clone().unbind()))?;
        let stats = py.import("sympy_bela.stats")?;
        let rv = stats.getattr("FiniteRV")?.call1(("_", density))?;
        let iterator = stats.getattr("sample_iter")?.call1((rv,))?;
        let sample = iterator.call_method0("__next__")?;
        self.current = Some(sample.clone().unbind());
        Ok(Some(sample.unbind()))
    }
}

#[pyfunction]
pub(super) fn markov_sample(process: &Bound<'_, PyAny>) -> PyResult<MarkovSample> {
    Ok(MarkovSample {
        process: require(process)?,
        current: None,
        states: vec![],
        rows: vec![],
        densities: None,
    })
}

//! `sample_iter`, `sample` and the sampling queries (`sampling_P`,
//! `sampling_E`, `sampling_density`) of `sympy/stats/rv.py`: realizations
//! of an expression of random symbols from its probability space's
//! samples, lambdified, keeping those that satisfy the condition.
use bela_stats::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

use pyo3::exceptions::PyStopIteration;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyTuple};

use super::sampling::{failed_import, import_module};
use super::{arg, done};
use crate::{Out, ctx};

#[pyclass(module = "sympy_bela._sympy_bela.stats")]
pub(super) struct SampleIter {
    backend: Py<SamplingBackend>,
}

#[pyclass(module = "sympy_bela._sympy_bela.stats")]
struct SamplingBackend {
    ps: Py<PyAny>,
    rvs: Vec<Py<PyAny>>,
    #[pyo3(get)]
    _st1_expr: Py<PyAny>,
    #[pyo3(get)]
    _st1_condition: Option<Py<PyAny>>,
    #[pyo3(get)]
    _st1_func: Py<PyAny>,
    #[pyo3(get)]
    _st1_given_fn: Option<Py<PyAny>>,
    #[pyo3(get)]
    _st1_recoverable: Py<PyTuple>,
    size: Py<PyAny>,
    library: String,
    seed: Py<PyAny>,
    /// `None`: infinitely many.
    #[pyo3(get)]
    _st1_numsamples: Option<Py<PyAny>>,
    #[pyo3(get, set)]
    _st1_count: usize,
    #[pyo3(get, set)]
    _st1_started: bool,
    #[pyo3(get, set)]
    _st1_drawn: Py<PyAny>,
}

/// `(size,)` for an int size, else `size`.
fn size_tuple<'py>(size: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    if size.is_instance_of::<PyInt>() {
        Ok(PyTuple::new(size.py(), [size])?.into_any())
    } else {
        Ok(size.clone())
    }
}

fn subs_dict<'py>(
    py: Python<'py>,
    rvs: &[Py<PyAny>],
    args: &[Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (rv, a) in rvs.iter().zip(args) {
        d.set_item(rv.bind(py), a)?;
    }
    Ok(d)
}

impl SamplingBackend {
    fn draw<'py>(&self, py: Python<'py>, size: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let kw = PyDict::new(py);
        kw.set_item("size", size)?;
        kw.set_item("library", &self.library)?;
        kw.set_item("seed", self.seed.bind(py))?;
        self.ps.bind(py).call_method("sample", (), Some(&kw))
    }

    fn args_at<'py>(
        &self,
        py: Python<'py>,
        d: &Bound<'py, PyAny>,
        i: usize,
    ) -> PyResult<Vec<Bound<'py, PyAny>>> {
        self.rvs
            .iter()
            .map(|rv| d.get_item(rv.bind(py))?.get_item(i))
            .collect()
    }

    // Draw and NumPy indexing remain Python adapter operations.
}

#[pymethods]
impl SampleIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let arguments = PyTuple::new(py, [self.backend.bind(py)])?;
        let result = crate::native::call(py, "_st1_sample_next", &arguments, None)?;
        let (present, value): (bool, Py<PyAny>) = result.bind(py).extract()?;
        Ok(present.then_some(value))
    }
}

#[pymethods]
impl SamplingBackend {
    fn _st1_size<'py>(
        &self,
        py: Python<'py>,
        n: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        PyTuple::new(py, [n])?.add(size_tuple(self.size.bind(py))?)
    }
    fn _st1_draw<'py>(
        &self,
        py: Python<'py>,
        size: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.draw(py, size)
    }
    fn _st1_args_at<'py>(
        &self,
        py: Python<'py>,
        batch: &Bound<'py, PyAny>,
        index: usize,
    ) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.args_at(py, batch, index)?)
    }
    fn _st1_substitutions<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyDict>> {
        subs_dict(py, &self.rvs, &args.iter().collect::<Vec<_>>())
    }
}

/// `sample_iter(expr, condition, size, library, numsamples, seed,
/// **kwargs)`; `numsamples` `None` for infinitely many.
#[pyfunction]
#[pyo3(signature = (expr, condition, size, library, numsamples, seed, kwargs = None))]
#[allow(clippy::too_many_arguments)]
pub(super) fn sample_iter(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    condition: Option<&Bound<'_, PyAny>>,
    size: &Bound<'_, PyAny>,
    library: &str,
    numsamples: &Bound<'_, PyAny>,
    seed: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<SampleIter> {
    if import_module(py, library).is_none() {
        return Err(failed_import(library));
    }
    let condition = condition.filter(|c| !c.is_none());
    let e = arg(expr)?;
    let ps = match condition {
        Some(cond) => done(
            ctx()
                .tuple(&[e.clone(), arg(cond)?])
                .and_then(|t| ctx().stats_pspace(&t)),
        )?,
        None => done(ctx().stats_pspace(&e))?,
    };
    let ps = Out(ps).into_pyobject(py)?;
    let rvs: Vec<Py<PyAny>> = ps
        .getattr("values")?
        .try_iter()?
        .map(|v| Ok(v?.unbind()))
        .collect::<PyResult<_>>()?;
    let sub = PyDict::new(py);
    for (j, plain) in crate::native::with_ctx(py, |c| {
        bela_native::ops::sampling_symbols::plain_random_symbols(c, &e)
    })? {
        sub.set_item(Out(j), Out(plain))?;
    }
    let expr = Out(e).into_pyobject(py)?.call_method1("subs", (sub,))?;
    let lambdify = py
        .import("sympy_bela.utilities.lambdify")?
        .getattr("lambdify")?;
    let rv_list = PyList::new(py, rvs.iter().map(|r| r.bind(py)))?;
    let kw = kwargs.map_or_else(|| PyDict::new(py), |k| k.copy().expect("dict copy"));
    let fn_kw = kw.copy()?;
    if library != "pymc" && library != "pymc3" {
        fn_kw.set_item("modules", library)?;
    }
    let func = lambdify.call((&rv_list, &expr), Some(&fn_kw))?;
    let given_fn = match condition {
        Some(cond) => Some(lambdify.call((&rv_list, cond), Some(&kw))?.unbind()),
        None => None,
    };
    let infinity = py
        .import("sympy_bela.core")?
        .getattr("S")?
        .getattr("Infinity")?;
    let infinite = numsamples.is(&infinity);
    Ok(SampleIter {
        backend: Bound::new(
            py,
            SamplingBackend {
                ps: ps.unbind(),
                rvs,
                _st1_expr: expr.unbind(),
                _st1_condition: condition.map(|c| c.clone().unbind()),
                _st1_func: func.unbind(),
                _st1_given_fn: given_fn,
                _st1_recoverable: PyTuple::new(
                    py,
                    [
                        py.get_type::<pyo3::exceptions::PyNameError>(),
                        py.get_type::<pyo3::exceptions::PyTypeError>(),
                    ],
                )?
                .unbind(),
                size: size.clone().unbind(),
                library: library.to_string(),
                seed: seed.clone().unbind(),
                _st1_numsamples: (!infinite).then(|| numsamples.clone().unbind()),
                _st1_count: 0,
                _st1_started: false,
                _st1_drawn: py.None(),
            },
        )?
        .unbind(),
    })
}

fn next_sample(py: Python<'_>, it: &mut SampleIter) -> PyResult<Py<PyAny>> {
    it.__next__(py)?.ok_or_else(|| PyStopIteration::new_err(()))
}

/// `sample(expr, condition, size, library, numsamples, seed, **kwargs)`.
#[pyfunction]
#[pyo3(signature = (expr, condition, size, library, numsamples, seed, kwargs = None))]
#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    condition: Option<&Bound<'_, PyAny>>,
    size: &Bound<'_, PyAny>,
    library: &str,
    numsamples: &Bound<'_, PyAny>,
    seed: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let mut it = sample_iter(py, expr, condition, size, library, numsamples, seed, kwargs)?;
    if numsamples.ne(1)? {
        let new_size = PyTuple::new(py, [numsamples])?.add(size)?;
        let message = format!(
            "
            The numsamples parameter to sympy.stats.sample() is deprecated.
            Either use a list comprehension, like

            [sample(...) for i in range({})]

            or add a dimension to size, like

            sample(..., size={})
            ",
            numsamples.str()?,
            new_size.str()?
        );
        let kw = PyDict::new(py);
        kw.set_item("deprecated_since_version", "1.9")?;
        kw.set_item(
            "active_deprecations_target",
            "deprecated-sympy-stats-numsamples",
        )?;
        py.import("sympy_bela.printing._compat")?
            .getattr("sympy_deprecation_warning")?
            .call((message,), Some(&kw))?;
        let range = py
            .import("builtins")?
            .getattr("range")?
            .call1((numsamples,))?;
        let out = PyList::empty(py);
        for _ in range.try_iter()? {
            out.append(next_sample(py, &mut it)?)?;
        }
        return Ok(out.into_any().unbind());
    }
    next_sample(py, &mut it)
}

/// All the samples of `sample_iter(expr, given_condition, library=library,
/// numsamples=numsamples, seed=seed, **kwargs)`.
#[allow(clippy::too_many_arguments)]
fn all_samples(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    given_condition: Option<&Bound<'_, PyAny>>,
    library: &str,
    numsamples: &Bound<'_, PyAny>,
    seed: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Vec<Py<PyAny>>> {
    let size = PyTuple::empty(py);
    let mut it = sample_iter(
        py,
        expr,
        given_condition,
        size.as_any(),
        library,
        numsamples,
        seed,
        kwargs,
    )?;
    let mut samples = vec![];
    while let Some(s) = it.__next__(py)? {
        samples.push(s);
    }
    Ok(samples)
}

fn finish_samples<'py>(
    py: Python<'py>,
    kind: &str,
    samples: Vec<Py<PyAny>>,
    numsamples: &Bound<'py, PyAny>,
    evalf: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let arguments = PyTuple::new(
        py,
        [
            kind.into_pyobject(py)?.into_any(),
            PyTuple::new(py, samples)?.into_any(),
            numsamples.clone(),
            evalf.into_pyobject(py)?.to_owned().into_any(),
        ],
    )?;
    crate::native::call(py, "_st1_sampling_result", &arguments, None)
        .map(|value| value.into_bound(py))
}

/// `sampling_P(condition, given_condition, library, numsamples, evalf,
/// seed, **kwargs)`: the fraction of samples satisfying `condition`.
#[pyfunction]
#[pyo3(signature = (condition, given_condition, library, numsamples, evalf, seed, kwargs = None))]
#[allow(clippy::too_many_arguments)]
pub(super) fn sampling_p(
    py: Python<'_>,
    condition: &Bound<'_, PyAny>,
    given_condition: Option<&Bound<'_, PyAny>>,
    library: &str,
    numsamples: &Bound<'_, PyAny>,
    evalf: bool,
    seed: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let samples = all_samples(
        py,
        condition,
        given_condition,
        library,
        numsamples,
        seed,
        kwargs,
    )?;
    Ok(finish_samples(py, "probability", samples, numsamples, evalf)?.unbind())
}

/// `sampling_E(expr, given_condition, library, numsamples, evalf, seed,
/// **kwargs)`: the mean of the samples.
#[pyfunction]
#[pyo3(signature = (expr, given_condition, library, numsamples, evalf, seed, kwargs = None))]
#[allow(clippy::too_many_arguments)]
pub(super) fn sampling_e(
    py: Python<'_>,
    expr: &Bound<'_, PyAny>,
    given_condition: Option<&Bound<'_, PyAny>>,
    library: &str,
    numsamples: &Bound<'_, PyAny>,
    evalf: bool,
    seed: &Bound<'_, PyAny>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let samples = all_samples(py, expr, given_condition, library, numsamples, seed, kwargs)?;
    Ok(finish_samples(py, "expectation", samples, numsamples, evalf)?.unbind())
}

/// `sampling_density(expr, given_condition, library, numsamples, seed,
/// **kwargs)`: how often each value is sampled.
#[pyfunction]
#[pyo3(signature = (expr, given_condition, library, numsamples, seed, kwargs = None))]
#[allow(clippy::too_many_arguments)]
pub(super) fn sampling_density<'py>(
    py: Python<'py>,
    expr: &Bound<'py, PyAny>,
    given_condition: Option<&Bound<'py, PyAny>>,
    library: &str,
    numsamples: &Bound<'py, PyAny>,
    seed: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyDict>> {
    let samples = all_samples(py, expr, given_condition, library, numsamples, seed, kwargs)?;
    finish_samples(py, "density", samples, numsamples, false)?
        .cast_into::<PyDict>()
        .map_err(Into::into)
}

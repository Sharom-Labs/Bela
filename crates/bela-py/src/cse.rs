//! `sympy.simplify.cse_main`, the extension module
//! `sympy_bela._sympy_bela.simplify.cse_main`: `cse` and its pre- and
//! postprocessing idioms are shared native operations
//! (`bela_native::ops::cse`); `numbered_symbols` (a Python
//! iterator calling a host class) is here.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet, PyString, PyTuple};

/// `numbered_symbols`' `start`, advanced by `start += 1`: an `int` natively,
/// any other object (`None`, a float) through Python's `+=`.
enum Counter {
    Int(num_bigint::BigInt),
    /// The value, and whether to add 1 before the next name.
    Obj(Py<PyAny>, bool),
}

/// The iterator `numbered_symbols` returns.
#[pyclass(module = "sympy_bela._sympy_bela.simplify.cse_main")]
struct NumberedSymbols {
    prefix: String,
    cls: Py<PyAny>,
    next: Counter,
    exclude: Py<PySet>,
    args: Py<PyTuple>,
    assumptions: Option<Py<PyDict>>,
}

#[pymethods]
impl NumberedSymbols {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        loop {
            let name = match &mut self.next {
                Counter::Int(i) => {
                    let name = format!("{}{}", self.prefix, i);
                    *i += 1;
                    name
                }
                Counter::Obj(o, advance) => {
                    // SymPy's generator adds 1 only when resumed.
                    if *advance {
                        let next = py
                            .import("operator")?
                            .getattr("iadd")?
                            .call1((o.bind(py), 1))?;
                        *o = next.unbind();
                    }
                    *advance = true;
                    format!("{}{}", self.prefix, o.bind(py).str()?)
                }
            };
            let mut args = vec![PyString::new(py, &name).into_any()];
            args.extend(self.args.bind(py).iter());
            let s = self.cls.bind(py).call(
                PyTuple::new(py, args)?,
                self.assumptions.as_ref().map(|d| d.bind(py)),
            )?;
            if !self.exclude.bind(py).contains(&s)? {
                return Ok(s);
            }
        }
    }
}

/// `numbered_symbols(prefix='x', cls=None, start=0, exclude=(), *args,
/// **assumptions)`: an infinite iterator of symbols `cls(f'{prefix}{i}')`
/// for `i = start, start + 1, ...`, skipping those in `exclude`.
#[pyfunction]
#[pyo3(
    signature = (prefix=crate::core::Arg::Omitted, cls=None, start=crate::core::Arg::Omitted, exclude=None, *args, **assumptions),
    text_signature = "(prefix='x', cls=None, start=0, exclude=(), *args, **assumptions)"
)]
fn numbered_symbols(
    py: Python<'_>,
    prefix: crate::core::Arg<'_>,
    cls: Option<Bound<'_, PyAny>>,
    start: crate::core::Arg<'_>,
    exclude: Option<Bound<'_, PyAny>>,
    args: &Bound<'_, PyTuple>,
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<NumberedSymbols> {
    let cls = match cls {
        Some(c) if !c.is_none() => c,
        _ => py.import("sympy_bela.sympy")?.getattr("Symbol")?,
    };
    let exclude = match exclude {
        Some(e) if e.is_truthy()? => PySet::new(py, e.try_iter()?.collect::<PyResult<Vec<_>>>()?)?,
        _ => PySet::empty(py)?,
    };
    Ok(NumberedSymbols {
        // SymPy's f"{prefix}{start}".
        prefix: match prefix {
            crate::core::Arg::Given(p) => p.str()?.to_string(),
            crate::core::Arg::Omitted => "x".to_string(),
        },
        cls: cls.unbind(),
        next: match start {
            crate::core::Arg::Omitted => Counter::Int(Default::default()),
            crate::core::Arg::Given(s) if s.is_exact_instance_of::<pyo3::types::PyInt>() => {
                Counter::Int(s.extract()?)
            }
            crate::core::Arg::Given(s) => Counter::Obj(s.unbind(), false),
        },
        exclude: exclude.unbind(),
        args: args.clone().unbind(),
        assumptions: assumptions.map(|d| d.clone().unbind()),
    })
}

pub(crate) fn register(simplify: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(simplify, "simplify.cse_main", |m| {
        crate::native::add_functions(
            m,
            &[
                "cse",
                "preprocess_for_cse",
                "postprocess_for_cse",
                "reps_toposort",
                "cse_separate",
                "cse_release_variables",
            ],
        )?;
        m.add_function(wrap_pyfunction!(numbered_symbols, m)?)?;
        Ok(())
    })?;
    Ok(())
}

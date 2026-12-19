//! Domain names for the `domain=` option and `PolyMatrix`'s `ring=`: the
//! parsing is `bela_polys::domain_names`; this converts its result to the
//! native constructor spec `(kind, gens)`, sympifying the generators.

use pyo3::exceptions::PyNotImplementedError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use bela_polys::domain_names::{self as dn, DomainName};

use crate::core::sympify::sympify_value;

type Spec<'py> = (Bound<'py, PyAny>, Vec<Bound<'py, PyAny>>);

fn sympify_all<'py>(py: Python<'py>, gens: &[String]) -> PyResult<Vec<Bound<'py, PyAny>>> {
    gens.iter()
        .map(|g| sympify_value(PyString::new(py, g).as_any()))
        .collect()
}

/// `(kind, gens)` for the native constructor from a domain name, or
/// `OptionError`.
#[pyfunction]
pub(crate) fn _domain_name_spec<'py>(py: Python<'py>, domain: &str) -> PyResult<Spec<'py>> {
    let text = |s: &str| PyString::new(py, s).into_any();
    match dn::parse_domain_name(domain).map_err(crate::OptionError::new_err)? {
        DomainName::Finite(p) => py
            .import("sympy_bela.polys")?
            .getattr("FiniteField")?
            .call1((p,))?
            .call_method0("_spec")?
            .extract(),
        DomainName::Ground(k) => Ok((text(&k), vec![])),
        DomainName::Composite(k, gens) => Ok((text(&k), sympify_all(py, &gens)?)),
    }
}

/// `(ground kind, ground gens, gens)` of a polynomial ring `K[gens]`
/// named by `name` (`str(ring)`), for `PolyMatrix`.
#[pyfunction]
#[allow(clippy::type_complexity)]
pub(crate) fn _ring_name_spec<'py>(
    py: Python<'py>,
    name: &str,
) -> PyResult<(
    Bound<'py, PyAny>,
    Vec<Bound<'py, PyAny>>,
    Vec<Bound<'py, PyAny>>,
)> {
    let Some((ground, gens)) = dn::split_ring_name(name) else {
        return Err(PyNotImplementedError::new_err(format!(
            "PolyMatrix over {}",
            name.replace(' ', "")
        )));
    };
    let (kind, dgens) = _domain_name_spec(py, &ground)?;
    Ok((kind, dgens, sympify_all(py, &gens)?))
}

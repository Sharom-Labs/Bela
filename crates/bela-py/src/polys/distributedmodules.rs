//! `sympy.polys.distributedmodules`: module elements as lists of
//! `(monomial, coefficient)` over a domain, with the algorithms of
//! `bela_polys::distributedmodules`.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_polys::distributedmodules::{self as dm, NormalForm, Sdm, Term};
use bela_polys::domain::Dom;

use crate::polys::conv::{coef_in, dom_of};
use crate::polys::errors::perr;
use crate::polys::orderings::order_of;

type Obj<'py> = Bound<'py, PyAny>;

fn monom(m: &Obj<'_>) -> PyResult<Vec<usize>> {
    m.extract()
}

fn monom_out<'py>(py: Python<'py>, m: &[usize]) -> PyResult<Obj<'py>> {
    Ok(PyTuple::new(py, m)?.into_any())
}

/// A module element, its coefficients converted into `k` (or, without a
/// domain, kept as integers and rationals of `QQ`).
fn sdm_in(f: &Obj<'_>, k: &Dom) -> PyResult<Sdm> {
    f.try_iter()?
        .map(|t| {
            let t = t?;
            Ok((monom(&t.get_item(0)?)?, coef_in(&t.get_item(1)?, k)?))
        })
        .collect()
}

fn sdms_in(g: &Obj<'_>, k: &Dom) -> PyResult<Vec<Sdm>> {
    g.try_iter()?.map(|f| sdm_in(&f?, k)).collect()
}

fn term_out<'py>(py: Python<'py>, t: &Term) -> PyResult<Obj<'py>> {
    Ok(PyTuple::new(
        py,
        [
            monom_out(py, &t.0)?,
            crate::polys::conv::coef_out_ctx(py, &t.1)?,
        ],
    )?
    .into_any())
}

fn sdm_out<'py>(py: Python<'py>, f: &[Term]) -> PyResult<Obj<'py>> {
    let items = f
        .iter()
        .map(|t| term_out(py, t))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(py, items)?.into_any())
}

fn sdms_out<'py>(py: Python<'py>, g: &[Sdm]) -> PyResult<Obj<'py>> {
    let items = g
        .iter()
        .map(|f| sdm_out(py, f))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(py, items)?.into_any())
}

// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__polys__distributedmodules__sdm_groebner!()]
#[pyfunction]
#[pyo3(signature = (G, NF, O, K, extended=false))]
#[allow(non_snake_case)]
fn sdm_groebner<'py>(
    G: &Obj<'py>,
    NF: &Obj<'py>,
    O: &Obj<'py>,
    K: &Obj<'py>,
    extended: bool,
) -> PyResult<Obj<'py>> {
    let py = G.py();
    let which = match NF.getattr("__name__")?.extract::<String>()?.as_str() {
        "sdm_nf_mora" => NormalForm::Mora,
        "sdm_nf_buchberger" => NormalForm::Buchberger,
        other => {
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(format!(
                "sdm_groebner with the normal form {other}"
            )));
        }
    };
    let k = dom_of(K)?;
    let (s, c) =
        dm::sdm_groebner(&sdms_in(G, &k)?, which, &order_of(O)?, &k, extended).map_err(perr)?;
    if extended {
        return Ok(PyTuple::new(py, [sdms_out(py, &s)?, sdms_out(py, &c)?])?.into_any());
    }
    sdms_out(py, &s)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    for f in [wrap_pyfunction!(sdm_groebner, m)?] {
        m.add_function(f)?;
    }
    crate::native::add_functions(
        m,
        &[
            "sdm_monomial_deg",
            "sdm_LC",
            "sdm_from_vector",
            "sdm_to_vector",
            "sdm_monomial_mul",
            "sdm_monomial_lcm",
        ],
    )
}

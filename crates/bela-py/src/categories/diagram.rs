//! Diagrams: construction, `hom`, subdiagrams.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use bela_categories::Diagram;
use bela_categories::Morphisms;
use bela_categories::OrdMap;
use bela_core::Expr;

use super::super::{Out, exprs, require};
use super::{check, with_cat};

type Items = Vec<(Out, Out)>;

/// `(premises, conclusions, objects)` for the Python class to build the
/// instance from.
type Parts = (Items, Items, Out);

fn items(m: OrdMap<Expr, Expr>) -> Items {
    m.into_items()
        .into_iter()
        .map(|(k, v)| (Out(k), Out(v)))
        .collect()
}

fn parts(d: Diagram) -> Parts {
    (items(d.premises), items(d.conclusions), Out(d.objects))
}

fn pairs(v: &Bound<'_, PyAny>) -> PyResult<Vec<(Expr, Expr)>> {
    let mut out = vec![];
    for item in v.try_iter()? {
        let (k, p): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
        out.push((require(&k)?, require(&p)?));
    }
    Ok(out)
}

/// `("list", morphisms)`, `("dict", [(morphism, properties), ...])` or
/// None.
fn morphisms(spec: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Morphisms>> {
    let Some(spec) = spec.filter(|s| !s.is_none()) else {
        return Ok(None);
    };
    let (kind, v): (String, Bound<'_, PyAny>) = spec.extract()?;
    match kind.as_str() {
        "list" => Ok(Some(Morphisms::List(exprs(&v)?))),
        "dict" => Ok(Some(Morphisms::Dict(pairs(&v)?))),
        _ => Err(PyValueError::new_err(format!("unknown morphisms {kind:?}"))),
    }
}

/// `Diagram(premises, conclusions)`.
#[pyfunction]
#[pyo3(signature = (premises=None, conclusions=None))]
fn _cat_diagram(
    premises: Option<&Bound<'_, PyAny>>,
    conclusions: Option<&Bound<'_, PyAny>>,
) -> PyResult<Parts> {
    let (p, c) = (morphisms(premises)?, morphisms(conclusions)?);
    with_cat(|cat| check(cat.diagram(p.as_ref(), c.as_ref())).map(parts))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_cat_diagram, m)?)?;
    Ok(())
}

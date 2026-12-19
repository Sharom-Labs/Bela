//! Morphisms and categories: construction, attributes and `str`.

use pyo3::prelude::*;
use bela_core::Expr;

use super::super::opaque::PyOpaqueClass;
use super::super::{Out, ctx, require};
use super::{check, with_cat};

fn name_arg(name: &Bound<'_, PyAny>, empty: &str) -> PyResult<Expr> {
    let value = crate::native::to_value(name)?;
    crate::native::with_ctx(name.py(), |c| {
        bela_native::ops::slim_lv1_categories::name_argument(c, &value, empty)
    })
}

#[pyfunction]
fn _cat_identity(class: &PyOpaqueClass, domain: &Bound<'_, PyAny>) -> PyResult<Out> {
    let domain = require(domain)?;
    with_cat(|c| check(c.identity(Some(class.class()), &domain)).map(Out))
}

#[pyfunction]
fn _cat_named(
    class: &PyOpaqueClass,
    domain: &Bound<'_, PyAny>,
    codomain: &Bound<'_, PyAny>,
    name: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let name = name_arg(name, "Empty morphism names not allowed.")?;
    let (d, c) = (require(domain)?, require(codomain)?);
    with_cat(|cat| check(cat.named(Some(class.class()), &d, &c, &name)).map(Out))
}

/// `CompositeMorphism(*components)`.
#[pyfunction]
fn _cat_composite(class: &PyOpaqueClass, components: &Bound<'_, PyAny>) -> PyResult<Out> {
    // Anything that isn't an expression isn't a morphism either: it stands
    // in as an empty `Str`, so that the core reports it in SymPy's order.
    let mut v = vec![];
    for x in components.try_iter()? {
        v.push(super::super::convert(&x?)?.unwrap_or_else(|| ctx().str_atom("")));
    }
    with_cat(|c| check(c.composite(Some(class.class()), &v)).map(Out))
}

/// `Category(name, objects, commutative_diagrams)`.
#[pyfunction]
fn _cat_category(
    class: &PyOpaqueClass,
    name: &Bound<'_, PyAny>,
    objects: &Bound<'_, PyAny>,
    diagrams: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let name = name_arg(name, "A Category cannot have an empty name.")?;
    let objects = require(objects)?;
    let diagrams = super::super::exprs(diagrams)?;
    with_cat(|c| check(c.category(class.class(), &name, &objects, diagrams)).map(Out))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_cat_identity, m)?)?;
    m.add_function(wrap_pyfunction!(_cat_named, m)?)?;
    m.add_function(wrap_pyfunction!(_cat_composite, m)?)?;
    m.add_function(wrap_pyfunction!(_cat_category, m)?)?;
    Ok(())
}

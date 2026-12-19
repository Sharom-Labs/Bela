//! Binding codecs for old polynomial/fraction/quotient ring domains.
use super::elements::ring_of;
use super::ideals::PyIdeal;
use crate::native::convert::retained_value;
use crate::polys::domains::wrap_dom;
use crate::polys::orderings::order_obj;
use crate::{Out, ctx};
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use std::sync::Arc;
use bela_native::ops::slim_po4_agca_rings;
use bela_polys::{
    agca::{AgcaRing, Module, Order},
    domain::Dom,
    rings::Gen,
};
use bela_polytools::prelude::*;

type Obj<'py> = Bound<'py, PyAny>;

pub(crate) fn gens_of(gens: &Bound<'_, PyTuple>) -> PyResult<Vec<Gen>> {
    crate::native::with_ctx(gens.py(), |c| {
        slim_po4_agca_rings::gens_of(c, &retained_value(gens.as_any()))
    })
}

pub(crate) fn order_in(order: Option<&Obj<'_>>, gens: &[Gen]) -> PyResult<Order> {
    crate::host_attach(|py| {
        crate::native::with_ctx(py, |c| {
            let order = order.map(retained_value);
            slim_po4_agca_rings::order_in(c, order.as_ref(), gens)
        })
    })
}

/// Publish the engine order through the source's order classes.
pub(crate) fn order_out<'py>(py: Python<'py>, order: &Order) -> PyResult<Obj<'py>> {
    match order {
        Order::Mono(m) => order_obj(py, *m),
        Order::Product(parts) => {
            let module = py.import("sympy_bela.polys.orderings")?;
            let getter = module.getattr("_ItemGetter")?;
            let args = parts
                .iter()
                .map(|(order, indices)| {
                    Ok(PyTuple::new(
                        py,
                        [order_out(py, order)?, getter.call1((indices.clone(),))?],
                    )?
                    .into_any())
                })
                .collect::<PyResult<Vec<_>>>()?;
            module
                .getattr("ProductOrder")?
                .call1(PyTuple::new(py, args)?)
        }
    }
}

pub(crate) fn quotient_ring_of(py: Python<'_>, base: &Dom, ideal: Arc<Module>) -> PyResult<Dom> {
    bela_native::ops::polys::agca::quotient_ring_of(base, ideal)
        .map_err(|error| crate::native::error(py, error))
}

pub(crate) const ATTRS: [&str; 8] = [
    "domain",
    "dom",
    "symbols",
    "gens",
    "ngens",
    "order",
    "ring",
    "base_ideal",
];

pub(crate) fn class_name(ring: &AgcaRing) -> &'static str {
    match ring {
        AgcaRing::Global(_) => "GlobalPolynomialRing",
        AgcaRing::Local(_) => "GeneralizedPolynomialRing",
        AgcaRing::Frac(_) => "FractionField",
        AgcaRing::Quot(_) => "QuotientRing",
    }
}

/// Frontend projection of domain metadata; mathematical construction is shared.
pub(crate) fn attr<'py>(py: Python<'py>, domain: &Dom, name: &str) -> PyResult<Obj<'py>> {
    let ring = ring_of(domain)?;
    let missing = || {
        pyo3::exceptions::PyAttributeError::new_err(format!(
            "'{}' object has no attribute '{name}'",
            class_name(ring)
        ))
    };
    match (ring, name) {
        (AgcaRing::Quot(q), "ring") => wrap_dom(py, q.base.clone()),
        (AgcaRing::Quot(q), "base_ideal") => PyIdeal::wrap(py, q.base.clone(), q.ideal.clone()),
        (AgcaRing::Quot(_), _) => Err(missing()),
        (_, "domain" | "dom") => wrap_dom(py, ring.ground_dom().clone()),
        (_, "symbols" | "gens") => {
            let old = ring.old().expect("an old ring");
            Ok(PyTuple::new(py, old.symbols().iter().map(|g| Out(ctx().gen_expr(g))))?.into_any())
        }
        (_, "ngens") => Ok(ring
            .old()
            .expect("an old ring")
            .ngens()
            .into_pyobject(py)?
            .into_any()),
        (AgcaRing::Global(old) | AgcaRing::Local(old), "order") => order_out(py, &old.order),
        _ => Err(missing()),
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "_old_poly_ring",
            "_old_frac_field",
            "_vector_to_sdm",
            "_sdm_to_vector",
            "_sdm_to_dics",
        ],
    )
}

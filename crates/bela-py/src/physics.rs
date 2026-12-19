//! Type-sensitive Python index dispatch; matrix algorithms live in core.
use crate::{Out, ctx, err, require};
#[allow(unused_imports)]
use bela_physics::prelude::*;
mod biomechanics;
mod control;
mod dimension_system;
mod dyadic;
mod fieldfunctions;
mod frame;
mod frame_graph;
mod frame_orientation;
mod frame_rotations;
mod inertia;
mod loads;
mod partial_velocity;
mod point;
pub(crate) mod quantum;
pub(crate) mod secondquant;
mod simplify;
mod vector;
mod vector_functions;
mod vector_printing;

use pyo3::prelude::*;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    biomechanics::register(m)?;
    control::register(m)?;
    quantum::register(m)?;
    dimension_system::register(m)?;
    frame::register(m)?;
    fieldfunctions::register(m)?;
    dyadic::register(m)?;
    frame_graph::register(m)?;
    frame_orientation::register(m)?;
    frame_rotations::register(m)?;
    partial_velocity::register(m)?;
    point::register(m)?;
    vector_functions::register(m)?;
    vector_printing::register(m)?;
    vector::register(m)?;
    inertia::register(m)?;
    loads::register(m)?;
    m.add_function(wrap_pyfunction!(_units_dimension, m)?)?;
    m.add_function(wrap_pyfunction!(_units_dimension_symbol, m)?)?;
    m.add_function(wrap_pyfunction!(_units_dimension_binary, m)?)?;
    Ok(())
}

#[pyfunction]
fn _units_dimension(name: &Bound<'_, PyAny>, symbol: &Bound<'_, PyAny>) -> PyResult<Out> {
    let name = if let Ok(s) = name.extract::<String>() {
        ctx().symbol(&s)
    } else {
        crate::core::sympify::sympify_expr(name).map_err(|_| {
            pyo3::exceptions::PyTypeError::new_err(
                "Dimension name needs to be a valid math expression",
            )
        })?
    };
    let symbol = if symbol.is_none() {
        None
    } else {
        let e = if let Ok(s) = symbol.extract::<String>() {
            ctx().symbol(&s)
        } else {
            require(symbol).map_err(|_| pyo3::exceptions::PyAssertionError::new_err(""))?
        };
        if !matches!(e.node(), bela_core::Node::Symbol(_)) {
            return Err(pyo3::exceptions::PyAssertionError::new_err(""));
        }
        Some(e)
    };
    ctx()
        .unit_dimension(&name, symbol.as_ref())
        .map(Out)
        .map_err(err)
}

#[pyfunction]
fn _units_dimension_symbol(d: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let e = require(d)?;
    let bela_core::Node::Compound(_, a) = e.node() else {
        unreachable!()
    };
    Ok(matches!(a[1].node(), bela_core::Node::Symbol(_)).then(|| Out(a[1].clone())))
}

#[pyfunction]
fn _units_dimension_binary(
    op: &str,
    d: &Bound<'_, PyAny>,
    other: &Bound<'_, PyAny>,
) -> PyResult<Out> {
    let other = if op == "mul" {
        require(other).ok()
    } else {
        crate::core::sympify::sympify_expr(other).ok()
    };
    ctx()
        .unit_dimension_binary(op, &require(d)?, other.as_ref())
        .map(Out)
        .map_err(err)
}

pub(crate) use simplify::_units_simplify;

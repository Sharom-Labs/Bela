//! `sympy.plotting.series`: the data series that turn expressions into
//! numerical plot data. The Python classes are shells; their methods are
//! these functions, called with the series instance.
use pyo3::prelude::*;

mod base;
mod color;
mod eval;
mod implicit;
mod interval_eval;
mod line;
mod parametric;
mod surface;

pub(crate) use base::_set_discretization_points as set_discretization_points;

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    eval::fill(m)?;
    base::fill(m)?;
    line::fill(m)?;
    parametric::fill(m)?;
    surface::fill(m)?;
    implicit::fill(m)?;
    color::fill(m)?;
    Ok(())
}

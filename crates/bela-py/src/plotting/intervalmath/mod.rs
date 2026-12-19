//! `sympy.plotting.intervalmath`: interval arithmetic with three-valued
//! validity, used to plot implicit regions.
use pyo3::prelude::*;

mod functions;
mod interval;
mod membership;

pub(crate) use interval::Interval;
pub(crate) use membership::IntervalMembership;

pub(crate) fn register(p: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(p, "plotting.intervalmath", |m| {
        crate::submodule::add(m, "plotting.intervalmath.interval_membership", |s| {
            s.add_class::<IntervalMembership>()
        })?;
        crate::submodule::add(m, "plotting.intervalmath.interval_arithmetic", |s| {
            s.add_class::<Interval>()?;
            s.add_class::<IntervalMembership>()
        })?;
        crate::submodule::add(m, "plotting.intervalmath.lib_interval", |s| {
            s.add_class::<Interval>()?;
            functions::fill(s)
        })?;
        Ok(())
    })?;
    Ok(())
}

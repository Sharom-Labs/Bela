//! `sympy.plotting.intervalmath`: a closed float interval with a
//! three-valued validity flag (`Some(true)` in the domain and continuous,
//! `Some(false)` outside the domain, `None` partly in it or
//! discontinuous), its arithmetic and comparisons, and the interval
//! versions of the elementary functions (`lib_interval`).

pub mod float;
pub mod functions;
mod interval;

pub use float::ZeroDivision;
pub use interval::Interval;

/// `fuzzy_and` over fuzzy values.
pub fn fuzzy_and(values: &[Option<bool>]) -> Option<bool> {
    let mut rv = Some(true);
    for v in values {
        match v {
            Some(false) => return Some(false),
            Some(true) => {}
            None => rv = None,
        }
    }
    rv
}

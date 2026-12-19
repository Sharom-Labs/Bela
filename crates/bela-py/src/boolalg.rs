//! Bindings for `bela_logic::boolalg`: normal forms and
//! `simplify_logic`.
#[allow(unused_imports)]
use bela_logic::prelude::*;

use pyo3::prelude::*;

use super::{Out, err, require};

#[pyfunction]
pub(crate) fn _to_nnf_opt(x: &Bound<'_, PyAny>, simplify: bool) -> PyResult<Out> {
    let e = require(x)?;
    e.context().to_nnf_opt(&e, simplify).map(Out).map_err(err)
}

#[pyfunction]
pub(crate) fn _is_literal(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(bela_core::boolean_support::is_literal(&require(x)?))
}

/// `Xor(*args, remove_true=remove_true)`.
#[pyfunction]
pub(crate) fn _xor(args: &Bound<'_, PyAny>, remove_true: bool) -> PyResult<Out> {
    super::ctx()
        .xor_opt(super::exprs(args)?, remove_true)
        .map(Out)
        .map_err(err)
}

/// `bool_map(bool1, bool2)`: `(simplified bool1, match)`, the match being
/// None, False or a list of pairs.
#[pyfunction]
pub(crate) fn _bool_map<'py>(
    py: Python<'py>,
    a: &Bound<'py, PyAny>,
    b: &Bound<'py, PyAny>,
) -> PyResult<(Out, Bound<'py, PyAny>)> {
    use bela_logic::boolmap::BoolMatch;
    let (a, b) = (require(a)?, require(b)?);
    let (s, m) = a.context().bool_map(&a, &b).map_err(err)?;
    let m = match m {
        BoolMatch::None => py.None().into_bound(py),
        BoolMatch::False => false.into_pyobject(py)?.to_owned().into_any(),
        BoolMatch::Map(v) => v
            .into_iter()
            .map(|(x, y)| (Out(x), Out(y)))
            .collect::<Vec<_>>()
            .into_pyobject(py)?
            .into_any(),
    };
    Ok((Out(s), m))
}

/// `_simplify_patterns_<name>()`.
#[pyfunction]
pub(crate) fn _simplify_patterns(name: &str) -> PyResult<Vec<(Out, Out)>> {
    let pats = super::ctx()
        .simplify_patterns(name)
        .map_err(err)?
        .ok_or_else(|| pyo3::exceptions::PyValueError::new_err(format!("no patterns {name:?}")))?;
    Ok(pats.into_iter().map(|(a, b)| (Out(a), Out(b))).collect())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_simplify_patterns, m)?)?;
    m.add_function(wrap_pyfunction!(_xor, m)?)?;
    m.add_function(wrap_pyfunction!(_bool_map, m)?)?;
    m.add_function(wrap_pyfunction!(_to_nnf_opt, m)?)?;
    m.add_function(wrap_pyfunction!(_is_literal, m)?)?;
    Ok(())
}

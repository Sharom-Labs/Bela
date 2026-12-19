//! assumptions adapter support.

use crate::*;

/// The names of the assumption facts (`"real"`, `"positive"`, ...).
#[pyfunction]
pub(crate) fn _fact_names() -> Vec<&'static str> {
    Fact::ALL.iter().map(|f| f.name()).collect()
}

/// Assumption keyword arguments as (fact, value) pairs; `None` values are
/// "not given", as in SymPy.
pub(crate) fn given_assumptions(
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<Vec<(Fact, bool)>> {
    let (given, custom) = given_assumptions_custom(assumptions)?;
    if let Some((k, _)) = custom.first() {
        return Err(PyValueError::new_err(format!("unknown assumption {k:?}")));
    }
    Ok(given)
}

/// [`given_assumptions`], with the keys outside SymPy's fact vocabulary
/// kept apart (a `Symbol` keeps them, as SymPy's `_sanitize` does).
pub(crate) fn given_assumptions_custom(
    assumptions: Option<&Bound<'_, PyDict>>,
) -> PyResult<(Vec<(Fact, bool)>, Vec<(String, bool)>)> {
    given_assumptions_custom_of(assumptions, "Symbol")
}

/// [`given_assumptions`] of class `class`'s constructor (`Dummy`, `Wild`, a
/// subclass), which SymPy's `_sanitize` names in its commutativity error.
pub(crate) fn given_assumptions_of(
    assumptions: Option<&Bound<'_, PyDict>>,
    class: &str,
) -> PyResult<Vec<(Fact, bool)>> {
    let (given, custom) = given_assumptions_custom_of(assumptions, class)?;
    if let Some((k, _)) = custom.first() {
        return Err(PyValueError::new_err(format!("unknown assumption {k:?}")));
    }
    Ok(given)
}

/// [`given_assumptions_custom`] of class `class`'s constructor.
pub(crate) fn given_assumptions_custom_of(
    assumptions: Option<&Bound<'_, PyDict>>,
    class: &str,
) -> PyResult<(Vec<(Fact, bool)>, Vec<(String, bool)>)> {
    let mut given = Vec::new();
    let mut custom = Vec::new();
    if let Some(d) = assumptions {
        for (k, v) in d.iter() {
            let k: String = k.extract()?;
            let Some(fact) = Fact::from_name(&k) else {
                if !v.is_none() {
                    custom.push((k, v.is_truthy()?));
                }
                continue;
            };
            // None means "not given", as in SymPy, except for
            // commutativity (`Symbol._sanitize`).
            // `fuzzy_bool(commutative)`: a value equal to neither True nor
            // False is an error too.
            if fact == Fact::Commutative && (v.is_none() || !(v.eq(true)? || v.eq(false)?)) {
                return Err(PyValueError::new_err(format!(
                    "{class} commutativity must be True or False."
                )));
            }
            if v.is_none() {
                continue;
            }
            given.push((fact, v.is_truthy()?));
        }
    }
    Ok((given, custom))
}

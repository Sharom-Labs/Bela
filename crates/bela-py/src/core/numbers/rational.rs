//! `Rational`'s constructor and methods.

use num_bigint::BigInt;
use num_traits::One;
use pyo3::types::{PyDict, PyFloat, PyInt, PyString};
use bela_core::number::decimal::float_fraction;
use bela_native::ops::slim_co1_numbers as native;

use super::*;

/// `Rational(p, q=None, gcd=None)`.
#[pyfunction]
#[pyo3(signature = (_cls, p, q=None, gcd=None))]
pub(crate) fn rational_new<'py>(
    _cls: &Bound<'py, PyAny>,
    p: &Bound<'py, PyAny>,
    q: Option<Bound<'py, PyAny>>,
    gcd: Option<Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = p.py();
    if let Some(g) = gcd.filter(|g| !g.is_none()) {
        return rational_new_gcd(_cls, p, q, &g);
    }
    if let Some(pn) = exact_integer(p)? {
        let qn = match q.as_ref().filter(|q| !q.is_none()) {
            Some(q) => exact_integer(q)?,
            None => Some(bela_core::Integer::ONE),
        };
        if let Some(qn) = qn {
            return obj(py, native::rational(ctx(), pn, qn).map_err(err)?);
        }
    }
    let (pn, pd) = fraction(p)?;
    let (qn, qd) = match q.filter(|q| !q.is_none()) {
        Some(q) => fraction(&q)?,
        None => (BigInt::one(), BigInt::one()),
    };
    obj(
        py,
        native::rational_fraction(ctx(), (pn, pd), (qn, qd)).map_err(err)?,
    )
}

/// `Rational(p, q, gcd=g)` (deprecated): `p` and `q` as `Rational(p, q)`
/// takes them, then `Rational._new(p, q, gcd)`, which divides out only `g`.
fn rational_new_gcd<'py>(
    cls: &Bound<'py, PyAny>,
    p: &Bound<'py, PyAny>,
    q: Option<Bound<'py, PyAny>>,
    g: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = p.py();
    let q = q.filter(|q| !q.is_none());
    // Without `q`, a Rational, float, Float or string returns before the
    // deprecation warning, as in SymPy.
    if q.is_none()
        && (ratio(p).is_some()
            || float_mpf(p).is_some()
            || p.is_instance_of::<PyFloat>()
            || p.is_instance_of::<PyString>())
    {
        return rational_new(cls, p, None, None);
    }
    let (pn, pd) = fraction(p)?;
    let (qn, qd) = match &q {
        Some(q) => fraction(q)?,
        None => (BigInt::one(), BigInt::one()),
    };
    let (p, q) = native::cross_fraction((pn, pd), (qn, qd));
    let kwargs = PyDict::new(py);
    kwargs.set_item("deprecated_since_version", "1.11")?;
    kwargs.set_item("active_deprecations_target", "deprecated-rational-gcd")?;
    // SymPy's stacklevel=4 skips `__new__` and the cache wrapper; this
    // constructor has no Python frames, so the caller is level 2.
    kwargs.set_item("stacklevel", 2)?;
    py.import("sympy_bela.utilities.exceptions")?
        .getattr("sympy_deprecation_warning")?
        .call(
            ("gcd is deprecated in Rational, use nsimplify instead",),
            Some(&kwargs),
        )?;
    obj(
        py,
        native::rational_gcd_with(ctx(), p, q, || g.extract(), err)?,
    )
}

/// The exact value of `v` (a Rational, Float, string, int, float or
/// Fraction) as a numerator and a positive denominator.
pub(crate) fn fraction(v: &Bound<'_, PyAny>) -> PyResult<(BigInt, BigInt)> {
    let py = v.py();
    if let Some(r) = ratio(v) {
        return Ok(r);
    }
    if let Some(m) = float_mpf(v) {
        return mpf_ratio(&m);
    }
    if v.is_exact_instance_of::<PyInt>() {
        return Ok((crate::pyint::big_from_py(v)?, BigInt::one()));
    }
    if v.is_exact_instance_of::<PyFloat>()
        && let Some(r) = float_fraction(v.extract::<f64>()?)
    {
        return Ok(r);
    }
    if let Ok(s) = v.cast::<PyString>()
        && let Some(r) = native::fraction_literal(s.to_str()?).map_err(crate::err)?
    {
        return Ok(r);
    }
    let host = crate::native::PyHost::new(py);
    let c = bela_native::Ctx::new(ctx(), &host);
    native::fraction_fallback(
        &c,
        &crate::native::convert::retained_value(v),
        Some(v.is_instance_of::<PyInt>() || v.is_instance_of::<PyFloat>()),
    )
    .map_err(|e| crate::native::error(py, e))
}

/// The exact value of a finite mpf.
pub(crate) fn mpf_ratio(m: &(u8, BigInt, BigInt, i64)) -> PyResult<(BigInt, BigInt)> {
    native::mpf_ratio(m).map_err(crate::mp_err)
}

/// The exact value of a finite mpf tuple, as a `fractions.Fraction`.
#[pyfunction]
pub(crate) fn _mpf_fraction<'py>(mpf: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = mpf.py();
    let m: (u8, BigInt, BigInt, i64) = mpf.extract()?;
    let (p, q) = mpf_ratio(&m)?;
    py.import("fractions")?.getattr("Fraction")?.call1((p, q))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(rational_new, m)?)?;
    m.add_function(wrap_pyfunction!(_mpf_fraction, m)?)?;
    Ok(())
}

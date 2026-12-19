//! numbers adapter support.

use crate::*;

/// `Float._new((sign, man, exp, bc), prec, zero)`.
#[pyfunction]
pub(crate) fn _float_new(sign: u8, man: BigInt, exp: i64, bc: i64, prec: i64, zero: bool) -> Out {
    let m = bela_core::bela_mp::Mpf::new(sign, man, exp, bc);
    Out(ctx().float_mpf(m, prec, zero))
}

/// `mlib.from_str(s, prec, round_nearest)`, as a Float (a zero stays one).
#[pyfunction]
pub(crate) fn _float_from_str(s: &str, prec: i64) -> PyResult<Out> {
    use bela_core::bela_mp::{Rnd, mpf};
    let m = mpf::from_str(s, prec, Rnd::Nearest)
        .map_err(|_| PyValueError::new_err(format!("string-float not recognized: {s}")))?;
    Ok(Out(ctx().float_mpf(m, prec, false)))
}

/// `mlib.from_float(v, prec, round_nearest)`, as a Float.
#[pyfunction]
pub(crate) fn _float_from_f64(v: f64, prec: i64) -> Out {
    use bela_core::bela_mp::{Rnd, mpf};
    Out(ctx().float_mpf(mpf::from_float(v, prec, Rnd::Nearest), prec, false))
}

pub(crate) type MpfTuple = (u8, BigInt, BigInt, i64);

pub(crate) fn mpf_of(t: &MpfTuple) -> bela_core::bela_mp::Mpf {
    bela_core::bela_mp::Mpf::new(t.0, t.1.clone(), t.2.clone(), t.3)
}

pub(crate) fn mp_err(e: bela_core::bela_mp::MpError) -> PyErr {
    use bela_core::bela_mp::MpError;
    match e {
        MpError::Memory => err(Error::Memory),
        MpError::UnboundLocal(message) => err(Error::UnboundLocal(message.into())),
        MpError::Overflow => err(Error::Overflow("too many digits in integer".into())),
        MpError::ShiftOverflow => err(Error::ShiftOverflow),
        MpError::OverflowMessage(message) => err(Error::Overflow(message.into())),
        MpError::ZeroDivision => pyo3::exceptions::PyZeroDivisionError::new_err("division by zero"),
        MpError::ZeroDivisionMessage(message) => cpython_messages::zero_division(message),
        MpError::ComplexResult => {
            pyo3::exceptions::PyNotImplementedError::new_err("identify: complex intermediate")
        }
        MpError::Value(m) => cpython_messages::value_error(m),
        MpError::Type(m) => PyTypeError::new_err(m),
        MpError::NoConvergence(message) => err(Error::NoConvergence(message.into())),
    }
}

/// `mpmath.pslq(x, tol, maxcoeff, maxsteps)` at precision `prec`, with
/// mpf values as `_mpf_` tuples.
#[pyfunction]
pub(crate) fn _mp_pslq(
    x: Vec<MpfTuple>,
    prec: i64,
    tol: Option<MpfTuple>,
    maxcoeff: BigInt,
    maxsteps: usize,
) -> PyResult<Option<Vec<BigInt>>> {
    let xs: Vec<_> = x.iter().map(mpf_of).collect();
    let tol = tol.as_ref().map(mpf_of);
    bela_core::bela_mp::identification::pslq(&xs, prec, tol.as_ref(), &maxcoeff, maxsteps)
        .map_err(mp_err)
}

/// `mpmath.findpoly(x, n)` at precision `prec`.
#[pyfunction]
pub(crate) fn _mp_findpoly(x: MpfTuple, n: usize, prec: i64) -> PyResult<Option<Vec<BigInt>>> {
    bela_core::bela_mp::identification::findpoly(&mpf_of(&x), n, prec).map_err(mp_err)
}

/// `mpmath.identify(x, constants, tol, maxcoeff, full)` at precision
/// `prec`, with the constants as a `{name: value}` dict's items.
#[pyfunction]
pub(crate) fn _mp_identify(
    x: MpfTuple,
    constants: Vec<(String, MpfTuple)>,
    tol: Option<MpfTuple>,
    maxcoeff: i64,
    full: bool,
    prec: i64,
) -> PyResult<Vec<String>> {
    let cs: Vec<_> = constants
        .iter()
        .map(|(n, v)| (n.clone(), mpf_of(v)))
        .collect();
    let tol = tol.as_ref().map(mpf_of);
    bela_core::bela_mp::identification::identify(
        &mpf_of(&x),
        &cs,
        tol.as_ref(),
        maxcoeff,
        full,
        prec,
    )
    .map_err(mp_err)
}

/// mpmath's `to_str(mpf, dps, strip_zeros, min_fixed, max_fixed,
/// show_zero_exponent)`.
#[pyfunction]
#[pyo3(signature = (mpf, dps, strip_zeros=true, min_fixed=None, max_fixed=None, show_zero_exponent=false))]
pub(crate) fn _mpf_to_str(
    mpf: (u8, BigInt, BigInt, i64),
    dps: i64,
    strip_zeros: bool,
    min_fixed: Option<i64>,
    max_fixed: Option<i64>,
    show_zero_exponent: bool,
) -> String {
    let m = bela_core::bela_mp::Mpf::new(mpf.0, mpf.1, mpf.2, mpf.3);
    bela_core::bela_mp::mpf::to_str(
        &m,
        dps,
        strip_zeros,
        min_fixed,
        max_fixed,
        show_zero_exponent,
    )
}

/// `prec_to_dps(n)` and `dps_to_prec(n)`.
#[pyfunction]
pub(crate) fn _prec_to_dps(n: i64) -> i64 {
    bela_core::prec_to_dps(n)
}

#[pyfunction]
pub(crate) fn _dps_to_prec(n: i64) -> i64 {
    bela_core::dps_to_prec(n)
}

/// `e < other` (op "<", "<=", ">" or ">=") for a `floor`, `ceiling` or
/// `frac` expression `e`, as their special methods compute it. Returns the
/// result and whether SymPy gives it as a Python bool.
#[pyfunction]
pub(crate) fn round_compare(
    e: &Bound<'_, PyAny>,
    op: &str,
    other: &Bound<'_, PyAny>,
) -> PyResult<(Out, bool)> {
    use bela_core::Compound as K;
    let k = match op {
        "<" => K::StrictLessThan,
        "<=" => K::LessThan,
        ">" => K::StrictGreaterThan,
        ">=" => K::GreaterThan,
        _ => return Err(PyValueError::new_err(format!("unknown operator {op:?}"))),
    };
    let (r, py_bool) = ctx()
        .round_compare(k, &require(e)?, &require(other)?)
        .map_err(err)?;
    Ok((Out(r), py_bool))
}

/// `c.approximation_interval(Integer)` (`integer`) or `(Rational)` for a
/// constant `c`, or None.
#[pyfunction]
pub(crate) fn approximation_interval(
    c: &Bound<'_, PyAny>,
    integer: bool,
) -> PyResult<Option<(Out, Out)>> {
    Ok(ctx()
        .approximation_interval(&require(c)?, integer)
        .map(|(a, b)| (Out(a), Out(b))))
}

/// `a % b` for a SymPy `Number` `a` (`Integer.__mod__` and the others).
#[pyfunction]
pub(crate) fn number_mod(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx()
        .number_mod_op(&require(a)?, &require(b)?)
        .map(Out)
        .map_err(err)
}

/// `Number.__divmod__(a, b)` for SymPy `Number`s.
#[pyfunction]
pub(crate) fn number_divmod(a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<(Out, Out)> {
    let (w, r) = ctx()
        .number_divmod(&require(a)?, &require(b)?)
        .map_err(err)?;
    Ok((Out(w), Out(r)))
}

/// `n.floor()` or `n.ceiling()` for a SymPy `Number` `n`.
#[pyfunction]
pub(crate) fn number_floor(n: &Bound<'_, PyAny>, ceil: bool) -> PyResult<Out> {
    ctx().number_floor(&require(n)?, ceil).map(Out).map_err(err)
}

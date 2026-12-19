//! Python codecs for the shared numerical conversion kernels.
use num_bigint::BigInt;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyTuple};
use bela_core::bela_mp::mpf::Mpf;
use bela_core::{Chop, EvalfDictOptions, EvalfParts, EvalfQuad, Number};
use bela_native::ops::slim_co1_evalf::{self as native, Mpmath, tuple_of};

use crate::core::sympify::sympify_strict;
use crate::{ctx, evalf_err, require};

const EXACT: i64 = 1 << 60;
type MpfTuple = (u8, BigInt, BigInt, i64);

pub(super) fn mpf_of(t: &Bound<'_, PyAny>) -> PyResult<Mpf> {
    let (s, m, e, b): MpfTuple = t.extract()?;
    Ok(Mpf::new(s, m, e, b))
}

fn acc<'py>(py: Python<'py>, a: Option<i64>) -> PyResult<Bound<'py, PyAny>> {
    Ok(match a {
        None => py.None().into_bound(py),
        Some(a) if a >= EXACT => PyFloat::new(py, f64::INFINITY).into_any(),
        Some(a) => a.into_pyobject(py)?.into_any(),
    })
}

fn part<'py>(py: Python<'py>, m: &Option<Mpf>) -> PyResult<Bound<'py, PyAny>> {
    Ok(match m {
        None => py.None().into_bound(py),
        Some(m) => tuple_of(m).into_pyobject(py)?.into_any(),
    })
}

fn parts_tuple<'py>(py: Python<'py>, p: &EvalfParts) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyTuple::new(
        py,
        [
            part(py, &p.re)?,
            part(py, &p.im)?,
            acc(py, p.re_acc)?,
            acc(py, p.im_acc)?,
        ],
    )?
    .into_any())
}

fn options(o: Option<&Bound<'_, PyAny>>) -> PyResult<EvalfDictOptions> {
    let mut r = EvalfDictOptions::default();
    let Some(o) = o.filter(|o| !o.is_none()) else {
        return Ok(r);
    };
    let d = o.cast::<PyDict>()?;
    if let Some(m) = d.get_item("maxprec")? {
        r.maxprec = Some(m.extract()?);
    }
    if let Some(c) = d.get_item("chop")? {
        r.chop = if c.is_instance_of::<pyo3::types::PyBool>() {
            c.extract::<bool>()?.then_some(Chop::On)
        } else if c.is_none() {
            None
        } else {
            Some(Chop::Tol(c.extract()?))
        };
    }
    if let Some(s) = d.get_item("strict")? {
        r.strict = s.is_truthy()?;
    }
    if let Some(q) = d.get_item("quad")? {
        r.quad_osc = !q.is_none() && q.eq("osc")?;
    }
    if let Some(s) = d.get_item("subs")?.filter(|s| !s.is_none()) {
        let mut v = vec![];
        for (k, val) in s.cast::<PyDict>()?.iter() {
            v.push((
                crate::core::sympify::sympify_expr(&k)?,
                crate::core::sympify::sympify_expr(&val)?,
            ));
        }
        r.subs = Some(v);
    }
    Ok(r)
}

fn zoo(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    crate::core::numbers::special(py, "zoo")
}

fn opt_mpf(v: &Bound<'_, PyAny>) -> PyResult<Option<Mpf>> {
    if !v.is_truthy()? {
        return Ok(None);
    }
    mpf_of(v).map(Some)
}

fn mpmath(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    py.import("mpmath")
}

pub(super) fn make_mpf<'py>(py: Python<'py>, m: &Mpf) -> PyResult<Bound<'py, PyAny>> {
    mpmath(py)?.call_method1("make_mpf", (tuple_of(m),))
}

pub(super) fn make_mpc<'py>(py: Python<'py>, re: &Mpf, im: &Mpf) -> PyResult<Bound<'py, PyAny>> {
    mpmath(py)?.call_method1("make_mpc", ((tuple_of(re), tuple_of(im)),))
}

fn make_number<'py>(py: Python<'py>, number: Mpmath) -> PyResult<Bound<'py, PyAny>> {
    match number {
        Mpmath::Integer(i) => i.into_pyobject(py).map(Bound::into_any),
        Mpmath::Real(m) => make_mpf(py, &m),
        Mpmath::Complex(re, im) => make_mpc(py, &re, &im),
        Mpmath::NativeFloat(e) => {
            let Some(Number::Float(f)) = e.as_number() else {
                unreachable!()
            };
            make_mpf(py, f.mpf())
        }
    }
}

fn quad_mpmath<'py>(py: Python<'py>, q: EvalfQuad) -> PyResult<Bound<'py, PyAny>> {
    make_number(py, native::quad_number(q).map_err(crate::err)?)
}

#[doc = bela_docs::sympy__core__evalf__quad_to_mpmath!()]
#[pyfunction]
#[pyo3(signature = (q, ctx=None))]
fn quad_to_mpmath<'py>(
    q: &Bound<'py, PyAny>,
    ctx: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = q.py();
    let _ = ctx;
    if let Ok(e) = require(q)
        && matches!(
            e.node(),
            bela_core::Node::Special(bela_core::Special::ComplexInfinity)
        )
    {
        return quad_mpmath(py, EvalfQuad::Zoo);
    }
    let t = q.cast::<PyTuple>()?;
    let p = EvalfParts {
        re: opt_mpf(&t.get_item(0)?)?,
        im: opt_mpf(&t.get_item(1)?)?,
        re_acc: None,
        im_acc: None,
    };
    quad_mpmath(py, EvalfQuad::Parts(p))
}

#[doc = ""]
#[pyfunction]
fn as_mpmath<'py>(
    x: &Bound<'py, PyAny>,
    prec: i64,
    options: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = x.py();
    let e = crate::core::sympify::sympify_expr(x)?;
    if let Some(s) = native::special_mpmath(&e) {
        return mpmath(py)?.getattr("mpf")?.call1((s,));
    }
    let o = self::options(Some(options))?;
    quad_mpmath(py, ctx().evalf_parts(&e, prec, &o).map_err(evalf_err)?)
}

/// SymPy's `_evalf_with_bounded_error(x, eps=None, m=0, options=None)`:
/// `x` evaluated to an absolute error below `eps` (or `2**-m`).
#[pyfunction]
#[pyo3(signature = (x, eps=None, m=None, options=None))]
fn _evalf_with_bounded_error<'py>(
    x: &Bound<'py, PyAny>,
    eps: Option<&Bound<'py, PyAny>>,
    m: Option<i64>,
    options: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = x.py();
    let c = ctx();
    let x = require(&sympify_strict(x)?)?;
    let eps = eps
        .filter(|e| !e.is_none())
        .map(|e| require(&sympify_strict(e)?))
        .transpose()?;
    let p = native::bounded_precision(c, &x, eps.as_ref(), m)
        .map_err(|e| crate::native::error(py, e))?;
    let o = self::options(options)?;
    match c.evalf_parts(&x, p, &o).map_err(evalf_err)? {
        EvalfQuad::Zoo => zoo(py),
        EvalfQuad::Parts(p) => parts_tuple(py, &p),
    }
}

/// `e._to_mpmath(prec, allow_ints=True)`: an int for an Integer (with
/// `allow_ints`), else an mpmath `mpf` or `mpc` at `prec` bits.
#[pyfunction]
#[pyo3(signature = (e, prec, allow_ints=true))]
fn _to_mpmath<'py>(
    e: &Bound<'py, PyAny>,
    prec: i64,
    allow_ints: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let x = require(e)?;
    if allow_ints && let Some(Number::Integer(i)) = x.as_number() {
        return i.to_big().into_pyobject(py).map(Bound::into_any);
    }
    make_number(
        py,
        native::to_mpmath(ctx(), &x, prec, allow_ints).map_err(|e| crate::native::error(py, e))?,
    )
}

/// `Rational._mpmath_(prec, rnd)`: the mpmath `mpf` of a Rational, which
/// `mpmath.mpmathify` takes.
#[pyfunction]
fn _rational_mpmath<'py>(
    r: &Bound<'py, PyAny>,
    prec: i64,
    rnd: &str,
) -> PyResult<Bound<'py, PyAny>> {
    make_mpf(
        r.py(),
        &native::rational_mpmath(&require(r)?, prec, rnd).map_err(crate::err)?,
    )
}

/// `Add._mpc_`: the mpc tuple of a sum `re + im*I` of numbers (each part
/// as `Float(part)._mpf_`); an AttributeError (so that `hasattr` is
/// False) for any other sum.
#[pyfunction]
fn _add_mpc(e: &Bound<'_, PyAny>) -> PyResult<(MpfTuple, MpfTuple)> {
    native::add_mpc(ctx(), &require(e)?).map_err(crate::err)
}

/// `Mul._mpc_`: the mpc tuple of a number `im*I` (`(Float(0)._mpf_,
/// Float(im)._mpf_)`); an AttributeError for any other product.
#[pyfunction]
fn _mul_mpc(e: &Bound<'_, PyAny>) -> PyResult<(MpfTuple, MpfTuple)> {
    native::mul_mpc(ctx(), &require(e)?).map_err(crate::err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_add_mpc, m)?)?;
    m.add_function(wrap_pyfunction!(_mul_mpc, m)?)?;
    m.add_function(wrap_pyfunction!(quad_to_mpmath, m)?)?;
    m.add_function(wrap_pyfunction!(as_mpmath, m)?)?;
    m.add_function(wrap_pyfunction!(_evalf_with_bounded_error, m)?)?;
    m.add_function(wrap_pyfunction!(_to_mpmath, m)?)?;
    m.add_function(wrap_pyfunction!(_rational_mpmath, m)?)?;
    Ok(())
}

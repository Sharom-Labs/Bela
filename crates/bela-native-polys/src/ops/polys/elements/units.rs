//! Units, square roots, inverses and powers of domain elements
//! (`K.is_unit`, `K.exsqrt`, `K.revert`, `K.invert`, `K.gcdex`, `K.pow`).

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom, PolyError};

use super::*;

/// `Ring.is_unit` (SymPy's `Domain` has none).
pub static IS_UNIT: Op = method(
    "Ring",
    "Ring.is_unit",
    "sympy.polys.domains.ring.Ring.is_unit",
    A,
    is_unit,
);
domain_method!(IS_SQUARE, "is_square", A, is_square);
domain_method!(EXSQRT, "exsqrt", A, exsqrt);
domain_method!(SQRT, "sqrt", A, sqrt);
domain_method!(REVERT, "revert", A, revert);
domain_method!(INVERT, "invert", AB, invert);
domain_method!(GCDEX, "gcdex", AB, gcdex);
domain_method!(HALF_GCDEX, "half_gcdex", AB, half_gcdex);
domain_method!(POW, "pow", AB, pow);

fn unit(d: &Dom, a: &Coef) -> bool {
    if a.is_zero() {
        return false;
    }
    if d.is_field() {
        return true;
    }
    match (d, a) {
        (Dom::Poly(r), Coef::Poly(p)) => p.is_ground() && unit(&r.dom, &p.constant()),
        (Dom::ZZ_I, Coef::GInt(g)) => &g.0 * &g.0 + &g.1 * &g.1 == BigInt::from(1),
        _ => d.is_one(a) || d.is_one(&d.neg(a)),
    }
}

/// `K.is_unit(a)`.
fn is_unit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    if let Dom::Agca(r) = &k {
        return Ok(Value::Bool(r.is_unit(&x).map_err(perr)?));
    }
    Ok(Value::Bool(unit(&k, &x)))
}

/// The base `Domain` method's bare `NotImplementedError`.
fn not_implemented(_what: &str, _k: &Dom) -> NativeError {
    NativeError::Core(Error::NotImplemented(String::new()))
}

/// `K.is_square(a)`.
fn is_square(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    Ok(Value::Bool(match (&k, &x) {
        (Dom::ZZ | Dom::QQ, _) => k.exsqrt(&x).is_some(),
        (Dom::FF(f), Coef::Mod(v)) => f.sqrt(v).is_some(),
        (Dom::RR(_), _) => k.is_nonnegative(&x),
        (Dom::CC(_), _) => true,
        _ => return Err(not_implemented("is_square", &k)),
    }))
}

/// `K.exsqrt(a)`: the exact square root, or None.
fn exsqrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    let x = elements::elem(ctx, &v, &k)?;
    Ok(match (&k, &x) {
        (Dom::ZZ | Dom::QQ, _) => match k.exsqrt(&x) {
            Some(r) => out(&k, r),
            None => Value::None,
        },
        (Dom::FF(f), Coef::Mod(m)) => match f.sqrt(m) {
            Some(r) => out(&k, Coef::Mod(r)),
            None => Value::None,
        },
        (Dom::RR(_), _) if !k.is_nonnegative(&x) => Value::None,
        // `a ** 0.5` of the mpmath element.
        (Dom::RR(_) | Dom::CC(_), _) => {
            ctx.host
                .call_method(&out(&k, x), "__pow__", vec![Value::Float(0.5)], vec![])?
        }
        _ => return Err(not_implemented("exsqrt", &k)),
    })
}

/// `K.sqrt(a)`: `ZZ`'s integer square root.
fn sqrt(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    match (&k, &x) {
        (Dom::ZZ, Coef::Int(n)) => {
            if n.is_negative() {
                // `int(a ** 0.5)` of a negative `int`: a complex.
                return Err(NativeError::Core(Error::Type(
                    "int() argument must be a string, a bytes-like object or a real number, not 'complex'".into(),
                )));
            }
            Ok(out(&k, Coef::Int(n.sqrt())))
        }
        _ => Err(not_implemented("sqrt", &k)),
    }
}

/// `K.revert(a)`: `1/a`.
fn revert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    if bela_polys::densetools::reversion::supported(&k) {
        let host = super::super::dense::reversion::Host {
            context: ctx,
            domain: &k,
        };
        return bela_polys::densetools::reversion::invert(&host, &a.value(1), k.is_field())
            .map_err(|error| super::super::dense::reversion::error(error, &k));
    }
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let r = k.revert(&x).map_err(|e| match e {
        // `Field.revert` and `Ring.revert`'s messages.
        PolyError::NotReversible => NativeError::Core(Error::Polynomial(format!(
            "NotReversible: {}",
            if k.is_field() {
                "zero is not reversible"
            } else {
                "only units are reversible in a ring"
            }
        ))),
        e => perr(e),
    })?;
    Ok(out(&k, r))
}

/// `K.invert(a, b)`: the inverse of `a` modulo `b`.
fn invert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(ctx, a, |d, x, y| d.invert(x, y).map_err(perr))
}

fn extended(ctx: &Ctx<'_>, a: &Args, half: bool) -> Result<Value> {
    let k = this(ctx, a)?;
    if k.is_composite() {
        // The ring element's own `gcdex`.
        let name = if half { "half_gcdex" } else { "gcdex" };
        let x = Value::element(&k, elements::elem(ctx, &a.value(1), &k)?);
        return ctx.host.call_method(&x, name, vec![a.value(2)], vec![]);
    }
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let y = elements::elem(ctx, &a.value(2), &k)?;
    let (s, t, h) = k.gcdex(&x, &y).map_err(perr)?;
    Ok(Value::Tuple(if half {
        vec![out(&k, s), out(&k, h)]
    } else {
        vec![out(&k, s), out(&k, t), out(&k, h)]
    }))
}

fn gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    extended(ctx, a, false)
}

fn half_gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    extended(ctx, a, true)
}

/// `K.pow(a, n)`.
fn pow(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let n = a.value(2);
    let Value::Int(e) = &n else {
        // `a ** n` of the element type.
        let x = Value::element(&k, elements::elem(ctx, &a.value(1), &k)?);
        return ctx.host.call_method(&x, "__pow__", vec![n], vec![]);
    };
    let e = e.to_big();
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let too_large =
        || NativeError::Core(Error::Polynomial("DomainError: exponent too large".into()));
    if e.is_negative() {
        if !k.is_field() {
            let x = Value::element(&k, x);
            return ctx.host.call_method(&x, "__pow__", vec![n], vec![]);
        }
        let inv = k
            .exquo(&k.one(), &x)
            .map_err(|e| zero_division(&k, &k.one(), "exquo", e))?;
        let m: usize = (-e).try_into().map_err(|_| too_large())?;
        return Ok(out(&k, k.pow(&inv, m)));
    }
    let m: usize = e.try_into().map_err(|_| too_large())?;
    Ok(out(&k, k.pow(&x, m)))
}

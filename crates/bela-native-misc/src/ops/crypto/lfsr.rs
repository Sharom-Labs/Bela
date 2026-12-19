//! Linear feedback shift registers over `GF(p)`: the generated sequence,
//! its autocorrelation and its connection polynomial (Berlekamp-Massey).

use std::sync::Arc;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::ToPrimitive;
use bela_core::{Error, Integer};
use bela_polys::domain::{Coef, Dom};
use bela_polys::ff::FFDom;

use super::count;
use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{index_error, list, type_error};
use crate::elements::element_of;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `v.modulus()` of a `GF(p)` element.
fn modulus(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match element_of(ctx, v)? {
        Some((Dom::FF(f), _)) => Ok(f.p.clone()),
        _ => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'modulus'",
            ctx.host.type_name(v)
        )))),
    }
}

/// `int(v)` of a `GF(p)` element (its symmetric representative when the
/// field is symmetric) or of an integer.
fn int_of(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = bela_native_polys::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match (&e.dom, &e.coef) {
                (Dom::FF(f), Coef::Mod(x)) => Ok(if f.sym && *x > &f.p / 2 {
                    x - &f.p
                } else {
                    x.clone()
                }),
                _ => Ok(ctx.host.int(v)?.to_big()),
            }
        }
        _ => Ok(ctx.host.int(v)?.to_big()),
    }
}

fn exact_list(v: &Value, name: &str) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) => Ok(xs.clone()),
        _ => Err(type_error(format!("{name} must be a list"))),
    }
}

fn lfsr_sequence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let key = exact_list(&a.value(0), "key")?;
    let fill = exact_list(&a.value(1), "fill")?;
    let first = key
        .first()
        .ok_or_else(|| index_error("list index out of range"))?;
    let p = modulus(ctx, first)?;
    let n = count(ctx, &a.value(2))?.max(0) as usize;
    let k = fill.len();
    if n != 0 && (fill.is_empty() || key.len() < k) {
        return Err(index_error("list index out of range"));
    }
    let residues = |xs: &[Value]| -> Result<Vec<BigInt>> {
        xs.iter()
            .map(|x| Ok(int_of(ctx, x)?.mod_floor(&p)))
            .collect()
    };
    let seq = bela_ntheory::lfsr_sequence(
        &residues(&key[..k.min(key.len())])?,
        &residues(&fill)?,
        n,
        &p,
    );
    let field = Dom::FF(Arc::new(FFDom::new(p, true)));
    let mut out: Vec<Value> = fill.iter().take(n).cloned().collect();
    out.extend(
        seq.into_iter()
            .skip(k)
            .map(|x| Value::element(&field, Coef::Mod(x))),
    );
    Ok(Value::List(out))
}

pub static LFSR_SEQUENCE: Op = Op::function(
    "lfsr_sequence",
    "sympy.crypto.crypto.lfsr_sequence",
    &[pos("key", Ty::Any), pos("fill", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    lfsr_sequence,
);

/// Python's `xs[:stop]` bound.
fn slice_stop(len: usize, stop: i64) -> usize {
    if stop < 0 {
        (len as i64 + stop).max(0) as usize
    } else {
        (stop as usize).min(len)
    }
}

/// Python's `xs[i]` position.
fn position(len: usize, i: i64) -> Result<usize> {
    let j = if i < 0 { i + len as i64 } else { i };
    if j < 0 || j >= len as i64 {
        return Err(index_error("list index out of range"));
    }
    Ok(j as usize)
}

fn lfsr_autocorrelation(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let l = a.value(0);
    let Value::List(items) = &l else {
        return Err(type_error(format!(
            "L (={}) must be a list",
            ctx.host.to_str(&l)?
        )));
    };
    let to_i64 = |v: Value| -> Result<i64> {
        ctx.host
            .int(&v)?
            .to_big()
            .to_i64()
            .ok_or_else(|| index_error("cannot fit 'int' into an index-sized integer"))
    };
    let period = to_i64(a.value(1))?;
    let k = to_i64(a.value(2))?;
    if period == 0 {
        // The empty sum divided by the period is symbolic 0/0.
        return Ok(Value::Expr(ctx.core.nan()));
    }
    let l0 = &items[..slice_stop(items.len(), period)];
    let l1: Vec<&Value> = l0.iter().chain(&l0[..slice_stop(l0.len(), k)]).collect();
    let mut tot = 0i64;
    for i in 0..period.max(0) {
        let x = int_of(ctx, l1[position(l1.len(), i)?])?;
        let y = int_of(ctx, l1[position(l1.len(), i + k)?])?;
        tot += if (x + y).is_even() { 1 } else { -1 };
    }
    Ok(Value::Expr(
        ctx.core
            .rational(Integer::from(tot), Integer::from(period))?,
    ))
}

pub static LFSR_AUTOCORRELATION: Op = Op::function(
    "lfsr_autocorrelation",
    "sympy.crypto.crypto.lfsr_autocorrelation",
    &[pos("L", Ty::Any), pos("P", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    lfsr_autocorrelation,
);

fn lfsr_connection_polynomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = list(ctx, &a.value(0))?;
    let first = s
        .first()
        .ok_or_else(|| index_error("list index out of range"))?;
    let p = modulus(ctx, first)?;
    let residues = s
        .iter()
        .map(|x| Ok(int_of(ctx, x)?.mod_floor(&p)))
        .collect::<Result<Vec<_>>>()?;
    let coeffs = bela_ntheory::lfsr_connection_polynomial(&residues, &p).ok_or_else(|| {
        NativeError::Core(Error::Polynomial(
            "GeneratorsNeeded: Cannot initialize from 'dict' without generators".into(),
        ))
    })?;
    let x = ctx.core.symbol("x");
    let mut terms = Vec::with_capacity(coeffs.len());
    for (i, c) in coeffs.into_iter().enumerate() {
        let power = ctx
            .core
            .pow(&x, &ctx.core.integer(Integer::from(i as i64)))?;
        terms.push(
            ctx.core
                .mul(vec![ctx.core.integer(Integer::from_big(c)), power])?,
        );
    }
    Ok(Value::Expr(ctx.core.add(terms)?))
}

pub static LFSR_CONNECTION_POLYNOMIAL: Op = Op::function(
    "lfsr_connection_polynomial",
    "sympy.crypto.crypto.lfsr_connection_polynomial",
    &[pos("s", Ty::Any)],
    Ty::Any,
    lfsr_connection_polynomial,
);

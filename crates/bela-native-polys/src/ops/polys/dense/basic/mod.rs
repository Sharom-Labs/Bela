//! `sympy.polys.densebasic`: basic tools for dense polynomials given as
//! nested lists. They are structural, as SymPy's: the coefficients are
//! kept as they are given and only their truth values (and the domain's
//! zero and one) are looked at. Borrowed copies and stripping live in
//! `container_polys`; random generation uses the shared stream service.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{Signed as _, ToPrimitive as _};
use bela_core::Error;

#[path = "structure.rs"]
pub mod structure;
use structure::{dup_reverse, ground, grounds, nest, raise, to_tuple, zeros};
pub use structure::{strip_u, strip0, zero, zero_p};
#[path = "term_conversion.rs"]
pub mod term_conversion;
use term_conversion::{dict_terms, from_terms, list_terms, to_dict, to_raw_dict, to_terms};
#[path = "coefficients.rs"]
pub mod coefficients;
use coefficients::{dup_nth, ground_lc, ground_nth, ground_p, ground_tc, lc, sign_p, tc, true_lt};
#[path = "degrees.rs"]
pub mod degrees;
use degrees::{degree_in, degree_list};
#[path = "validation.rs"]
pub mod validation;
use validation::validate;
#[path = "exponents.rs"]
pub mod exponents;
use exponents::{
    dmp_deflate, dmp_inflate, dmp_multi_deflate, dmp_terms_gcd, dup_deflate, dup_inflate,
    dup_multi_deflate, dup_terms_gcd,
};
#[path = "mapping.rs"]
pub mod mapping;
use mapping::{dmp_apply_pairs, dmp_slice_in, dup_apply_pairs, dup_slice};
#[path = "variables.rs"]
pub mod variables;
use variables::{eject, exclude, include, inject, permute, swap};
#[path = "coercion.rs"]
pub mod coercion;
use coercion::{convert, from_sympy, normal};
use bela_polys::domain::{Coef, Dom};

use super::{coef_in, dfn};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

pub fn index_error(msg: String) -> NativeError {
    NativeError::Core(Error::Index(msg))
}

/// The items of a list (or tuple).
pub fn items<'a>(ctx: &Ctx<'_>, f: &'a Value) -> Result<&'a [Value]> {
    match f {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs),
        f => Err(NativeError::Core(Error::Type(format!(
            "expected a list, got {}",
            ctx.host.type_name(f)
        )))),
    }
}

pub fn truthy(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    match v {
        Value::Int(i) => Ok(!i.is_zero()),
        v => ctx.truthy(v),
    }
}

/// `K.zero` / `K.one` of a domain argument.
pub fn kzero(ctx: &Ctx<'_>, k: &Value) -> Result<Value> {
    let k = super::super::domains::dom(ctx, k)?;
    Ok(Value::element(&k, k.zero()))
}

pub fn kone(ctx: &Ctx<'_>, k: &Value) -> Result<Value> {
    let k = super::super::domains::dom(ctx, k)?;
    Ok(Value::element(&k, k.one()))
}

/// `a == b` (Python's equality of coefficients).
pub fn veq(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x == y),
        (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && crate::models::transport::ELEM
                    .borrow(&__n16_payload_1)
                    .is_some()
                && {
                    let x = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    let y = crate::models::transport::ELEM
                        .borrow(&__n16_payload_1)
                        .expect("checked descriptor");
                    x.dom == y.dom
                } =>
        {
            let x = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            let y = crate::models::transport::ELEM
                .borrow(&__n16_payload_1)
                .expect("checked descriptor");
            Ok(x.coef == y.coef)
        }
        (Value::Int(_), Value::Payload(__n16_payload_0))
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let i = if matches!(a, Value::Int(_)) { a } else { b };
                Ok(coef_in(ctx, i, &e.dom).is_ok_and(|c| c == e.coef))
            }
        }
        (Value::Payload(__n16_payload_0), Value::Int(_))
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let i = if matches!(a, Value::Int(_)) { a } else { b };
                Ok(coef_in(ctx, i, &e.dom).is_ok_and(|c| c == e.coef))
            }
        }
        _ => ctx.host.eq(a, b),
    }
}

pub fn int(n: i64) -> Value {
    Value::int(n)
}

pub fn monom(m: &[i64]) -> Value {
    Value::Tuple(m.iter().map(|&e| int(e)).collect())
}

pub fn ninf() -> Value {
    Value::Float(f64::NEG_INFINITY)
}

pub fn deg(d: Option<i64>) -> Value {
    match d {
        Some(d) => int(d),
        None => ninf(),
    }
}

/// Wrap a value in singleton lists, using the adapter's list allocator.
/// Shared by the value kernels and borrowed host-list shortcuts.
pub fn nest_with<T>(mut value: T, levels: i64, mut wrap: impl FnMut(T) -> T) -> T {
    for _ in 0..levels {
        value = wrap(value);
    }
    value
}

/// Descend through singleton coefficient lists. A non-singleton means the
/// polynomial is neither zero nor ground at the requested level.
pub fn descend_single<T, E>(
    mut value: T,
    levels: i64,
    mut step: impl FnMut(T) -> std::result::Result<Option<T>, E>,
) -> std::result::Result<Option<T>, E> {
    for _ in 0..levels {
        let Some(next) = step(value)? else {
            return Ok(None);
        };
        value = next;
    }
    Ok(Some(value))
}

/// Groundness without a specified coefficient, through borrowed views.
pub fn ground_p_none<T, E>(
    value: T,
    levels: i64,
    step: impl FnMut(T) -> std::result::Result<Option<T>, E>,
    len: impl FnOnce(T) -> std::result::Result<usize, E>,
) -> std::result::Result<bool, E> {
    match descend_single(value, levels, step)? {
        Some(value) => Ok(len(value)? <= 1),
        None => Ok(false),
    }
}

/// Follow leading/trailing coefficients through all levels, including the
/// ground polynomial. The host supplies indexing and its empty-list rule.
pub fn ground_edge<T, E>(
    mut value: T,
    levels: i64,
    mut edge: impl FnMut(T) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    for _ in 0..levels {
        value = edge(value)?;
    }
    edge(value)
}

/// `dmp_degree(f, u)`: None for zero (`-oo`).
pub fn degree(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<Option<i64>> {
    if zero_p(ctx, f, u)? {
        return Ok(None);
    }
    Ok(Some(items(ctx, f)?.len() as i64 - 1))
}

pub type Terms = Vec<(Vec<i64>, Value)>;

/// The terms of an ejected coefficient (monomials in the domain's generators).
pub type Ejected = Vec<(Vec<usize>, Coef)>;

pub fn ints(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<Vec<i64>> {
    let xs = match v {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        })?,
    };
    xs.iter().map(|x| ctx.index(x, name)).collect()
}

pub fn nth_index(ctx: &Ctx<'_>, f: &Value, n: i64, u: i64) -> Result<usize> {
    let len = items(ctx, f)?.len() as i64;
    let d = degree(ctx, f, u)?.unwrap_or(-1);
    let i = d - n;
    Ok(if i < 0 { i + len } else { i } as usize)
}

pub fn dmp_nth(ctx: &Ctx<'_>, f: &Value, n: &Value, u: i64) -> Result<Value> {
    // `n` is any int: one past the list (even past a machine word) is the
    // zero of the next level.
    let n = ctx.host.index_integer(n)?.to_big();
    let it = items(ctx, f)?;
    if n.is_negative() {
        return Err(index_error(format!("'n' must be non-negative, got {n}")));
    }
    let Some(n) = n.to_i64().filter(|&n| (n as u64) < it.len() as u64) else {
        return Ok(zero(u - 1));
    };
    Ok(it[nth_index(ctx, f, n, u)?].clone())
}
#[path = "ops.rs"]
pub mod ops;
pub use ops::*;

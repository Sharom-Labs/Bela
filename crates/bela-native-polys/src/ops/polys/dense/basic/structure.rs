use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `dmp_zero(u)`.
pub fn zero(u: i64) -> Value {
    nest_with(Value::List(vec![]), u, |v| Value::List(vec![v]))
}

/// `dmp_zero_p(f, u)`.
pub fn zero_p(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<bool> {
    let f = descend_single(f, u, |f| {
        let it = items(ctx, f)?;
        Ok::<_, NativeError>((it.len() == 1).then(|| &it[0]))
    })?;
    match f {
        Some(f) => Ok(!ctx.truthy(f)?),
        None => Ok(false),
    }
}

/// `dmp_ground(c, u)`.
pub fn ground(ctx: &Ctx<'_>, c: &Value, u: i64) -> Result<Value> {
    if !truthy(ctx, c)? {
        return Ok(zero(u));
    }
    Ok(nest_with(c.clone(), u.saturating_add(1), |v| {
        Value::List(vec![v])
    }))
}

/// `dup_strip(f)`.
pub fn strip0(ctx: &Ctx<'_>, f: &Value) -> Result<Value> {
    let it = items(ctx, f)?;
    if it.is_empty() || truthy(ctx, &it[0])? {
        return Ok(f.clone());
    }
    let mut i = 0;
    while i < it.len() && !truthy(ctx, &it[i])? {
        i += 1;
    }
    Ok(slice(f, it[i..].to_vec()))
}

/// A slice of `f` (`f[i:]`): a list or tuple as `f` is.
fn slice(f: &Value, v: Vec<Value>) -> Value {
    match f {
        Value::Tuple(_) => Value::Tuple(v),
        _ => Value::List(v),
    }
}

/// `dmp_strip(f, u)`.
pub fn strip_u(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<Value> {
    if u == 0 {
        return strip0(ctx, f);
    }
    if zero_p(ctx, f, u)? {
        return Ok(f.clone());
    }
    let it = items(ctx, f)?;
    let mut i = 0;
    while i < it.len() && zero_p(ctx, &it[i], u - 1)? {
        i += 1;
    }
    if i == it.len() {
        return Ok(zero(u));
    }
    Ok(slice(f, it[i..].to_vec()))
}

// --- reshaping ---

pub fn dup_reverse(ctx: &Ctx<'_>, f: &Value) -> Result<Value> {
    let mut it = items(ctx, f)?.to_vec();
    it.reverse();
    strip0(ctx, &Value::List(it))
}

pub fn to_tuple(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<Value> {
    let it = items(ctx, f)?;
    if u == 0 {
        return Ok(Value::Tuple(it.to_vec()));
    }
    Ok(Value::Tuple(
        it.iter()
            .map(|c| to_tuple(ctx, c, u - 1))
            .collect::<Result<_>>()?,
    ))
}

pub fn zeros(ctx: &Ctx<'_>, n: i64, u: i64, k: &Value) -> Result<Value> {
    let mut v = vec![];
    for _ in 0..n {
        v.push(if u < 0 { kzero(ctx, k)? } else { zero(u) });
    }
    Ok(Value::List(v))
}

pub fn grounds(ctx: &Ctx<'_>, c: &Value, n: i64, u: i64) -> Result<Value> {
    let mut v = vec![];
    for _ in 0..n {
        v.push(if u < 0 { c.clone() } else { ground(ctx, c, u)? });
    }
    Ok(Value::List(v))
}

pub fn nest(ctx: &Ctx<'_>, f: &Value, l: i64) -> Result<Value> {
    if !matches!(f, Value::List(_)) {
        return ground(ctx, f, l);
    }
    let mut f = f.clone();
    for _ in 0..l {
        f = Value::List(vec![f]);
    }
    Ok(f)
}

pub fn raise(ctx: &Ctx<'_>, f: &Value, l: i64, u: i64) -> Result<Value> {
    if l == 0 {
        return Ok(f.clone());
    }
    let it = items(ctx, f)?;
    if u == 0 {
        if it.is_empty() {
            return Ok(zero(l));
        }
        return Ok(Value::List(
            it.iter()
                .map(|c| ground(ctx, c, l - 1))
                .collect::<Result<_>>()?,
        ));
    }
    Ok(Value::List(
        it.iter()
            .map(|c| raise(ctx, c, l, u - 1))
            .collect::<Result<_>>()?,
    ))
}

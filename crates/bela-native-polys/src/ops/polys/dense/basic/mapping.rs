use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn dup_slice(ctx: &Ctx<'_>, f: &Value, m: i64, n: i64, k: &Value) -> Result<Value> {
    let it = items(ctx, f)?;
    let len = it.len() as i64;
    // Python slice bounds clamp even when m/n are negative or extreme.
    let mm = len.saturating_sub(m).clamp(0, len);
    let nn = len.saturating_sub(n).clamp(0, len);
    let mut s: Vec<Value> = if nn < mm {
        it[nn as usize..mm as usize].to_vec()
    } else {
        vec![]
    };
    let z = kzero(ctx, k)?;
    let mut i = 0;
    while i < s.len() && veq(ctx, &s[i], &z)? {
        if matches!(f, Value::Tuple(_)) {
            return Err(Error::Attribute("'tuple' object has no attribute 'pop'".into()).into());
        }
        i += 1;
    }
    s.drain(..i);
    if s.is_empty() {
        return Ok(Value::List(vec![]));
    }
    if matches!(f, Value::Tuple(_)) {
        return Err(
            Error::Type("can only concatenate tuple (not \"list\") to tuple".into()).into(),
        );
    }
    for _ in 0..m {
        s.push(z.clone());
    }
    Ok(Value::List(s))
}

/// `a + b` of two coefficients of `K`.
fn add_coef(ctx: &Ctx<'_>, a: &Value, b: &Value, k: &Dom) -> Result<Value> {
    if let (Value::Int(x), Value::Int(y)) = (a, b) {
        return Ok(Value::Int(bela_core::Integer::from(
            x.to_big() + y.to_big(),
        )));
    }
    let (x, y) = (coef_in(ctx, a, k)?, coef_in(ctx, b, k)?);
    Ok(Value::element(k, k.add(&x, &y)))
}

pub fn dmp_slice_in(
    ctx: &Ctx<'_>,
    f: &Value,
    m: i64,
    n: i64,
    j: i64,
    u: i64,
    k: &Value,
) -> Result<Value> {
    if j < 0 || j > u {
        return Err(index_error(format!("-{u} <= j < {u} expected, got {j}")));
    }
    if u == 0 {
        return dup_slice(ctx, f, m, n, k);
    }
    let kd = super::super::super::domains::dom(ctx, k)?;
    let mut g: Terms = vec![];
    for (mut mon, c) in to_terms(ctx, f, u)? {
        let e = mon[j as usize];
        if e < m || e >= n {
            mon[j as usize] = 0;
        }
        match g.iter_mut().find(|(x, _)| *x == mon) {
            Some(slot) => slot.1 = add_coef(ctx, &slot.1, &c, &kd)?,
            None => g.push((mon, c)),
        }
    }
    from_terms(ctx, &g, u, &Value::element(&kd, kd.zero()))
}

pub fn dup_apply_pairs(
    ctx: &Ctx<'_>,
    f: &Value,
    g: &Value,
    h: &Value,
    args: &Value,
    k: &Value,
) -> Result<Value> {
    let z = kzero(ctx, k)?;
    let (mut a, mut b) = (items(ctx, f)?.to_vec(), items(ctx, g)?.to_vec());
    while a.len() < b.len() {
        a.insert(0, z.clone());
    }
    while b.len() < a.len() {
        b.insert(0, z.clone());
    }
    let extra = items(ctx, args)?;
    let mut out = vec![];
    for (x, y) in a.into_iter().zip(b) {
        let mut call = vec![x, y];
        call.extend(extra.iter().cloned());
        out.push(ctx.host.call(h, call)?);
    }
    strip0(ctx, &Value::List(out))
}

pub fn dmp_apply_pairs(
    ctx: &Ctx<'_>,
    f: &Value,
    g: &Value,
    h: &Value,
    args: &Value,
    u: i64,
    k: &Value,
) -> Result<Value> {
    if u == 0 {
        return dup_apply_pairs(ctx, f, g, h, args, k);
    }
    let (mut a, mut b) = (items(ctx, f)?.to_vec(), items(ctx, g)?.to_vec());
    while a.len() < b.len() {
        a.insert(0, zero(u - 1));
    }
    while b.len() < a.len() {
        b.insert(0, zero(u - 1));
    }
    let out = a
        .iter()
        .zip(&b)
        .map(|(x, y)| dmp_apply_pairs(ctx, x, y, h, args, u - 1, k))
        .collect::<Result<Vec<_>>>()?;
    strip_u(ctx, &Value::List(out), u)
}

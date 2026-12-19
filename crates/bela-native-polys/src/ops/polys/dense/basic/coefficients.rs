use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

// --- leading and trailing coefficients, degrees ---

pub fn lc(ctx: &Ctx<'_>, f: &Value, k: &Value) -> Result<Value> {
    match items(ctx, f)?.first() {
        Some(c) => Ok(c.clone()),
        None => kzero(ctx, k),
    }
}

pub fn tc(ctx: &Ctx<'_>, f: &Value, k: &Value) -> Result<Value> {
    match items(ctx, f)?.last() {
        Some(c) => Ok(c.clone()),
        None => kzero(ctx, k),
    }
}

pub fn ground_lc(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    ground_edge(f.clone(), u, |f| lc(ctx, &f, k))
}

pub fn ground_tc(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    ground_edge(f.clone(), u, |f| tc(ctx, &f, k))
}

pub fn true_lt(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let mut m = vec![];
    let mut f = f.clone();
    for _ in 0..u {
        let it = items(ctx, &f)?;
        m.push(it.len() as i64 - 1);
        f = it
            .first()
            .cloned()
            .ok_or_else(|| index_error("list index out of range".into()))?;
    }
    let n = items(ctx, &f)?.len() as i64;
    m.push(if n == 0 { 0 } else { n - 1 });
    Ok(Value::Tuple(vec![monom(&m), lc(ctx, &f, k)?]))
}

pub fn dup_nth(ctx: &Ctx<'_>, f: &Value, n: i64, k: &Value) -> Result<Value> {
    let it = items(ctx, f)?;
    if n < 0 {
        return Err(index_error(format!("'n' must be non-negative, got {n}")));
    }
    if n as usize >= it.len() {
        return kzero(ctx, k);
    }
    Ok(it[it.len() - 1 - n as usize].clone())
}

pub fn ground_nth(ctx: &Ctx<'_>, f: &Value, nn: &Value, u: i64, k: &Value) -> Result<Value> {
    let mut f = f.clone();
    let mut v = u;
    for n in ints(ctx, nn, "N")? {
        if n < 0 {
            return Err(index_error(format!("`n` must be non-negative, got {n}")));
        }
        let it = items(ctx, &f)?;
        if n as usize >= it.len() {
            return kzero(ctx, k);
        }
        let i = nth_index(ctx, &f, n, v)?;
        f = items(ctx, &f)?[i].clone();
        v -= 1;
    }
    Ok(f)
}

pub fn ground_p(ctx: &Ctx<'_>, f: &Value, c: Option<&Value>, u: i64) -> Result<bool> {
    if let Some(c) = c
        && !truthy(ctx, c)?
    {
        return zero_p(ctx, f, u);
    }
    if c.is_none() {
        return ground_p_none(
            f,
            u,
            |f| {
                let it = items(ctx, f)?;
                Ok::<_, NativeError>((it.len() == 1).then(|| &it[0]))
            },
            |f| Ok(items(ctx, f)?.len()),
        );
    }
    let Some(f) = descend_single(f, u, |f| {
        let it = items(ctx, f)?;
        Ok::<_, NativeError>((it.len() == 1).then(|| &it[0]))
    })?
    else {
        return Ok(false);
    };
    let it = items(ctx, f)?;
    match c {
        None => Ok(it.len() <= 1),
        Some(c) => Ok(it.len() == 1 && veq(ctx, &it[0], c)?),
    }
}

pub fn sign_p(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value, positive: bool) -> Result<bool> {
    let kd = super::super::super::domains::dom(ctx, k)?;
    let mut g = f.clone();
    for _ in 0..=u {
        g = match items(ctx, &g)?.first() {
            Some(c) => c.clone(),
            None => Value::element(&kd, kd.zero()),
        };
    }
    let c = coef_in(ctx, &g, &kd)?;
    Ok(if positive {
        kd.is_positive(&c)
    } else {
        kd.is_negative(&c)
    })
}

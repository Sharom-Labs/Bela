use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use num_integer::Integer as _;

fn igcd(a: i64, b: i64) -> i64 {
    a.gcd(&b)
}

/// The deflation factor of a `dup` (1 when there is none).
fn dup_factor(ctx: &Ctx<'_>, f: &[Value]) -> Result<i64> {
    if f.len() <= 1 {
        return Ok(1);
    }
    let mut g = 0;
    for i in 0..f.len() {
        if !truthy(ctx, &f[f.len() - 1 - i])? {
            continue;
        }
        g = igcd(g, i as i64);
        if g == 1 {
            return Ok(1);
        }
    }
    Ok(g)
}

fn step(f: &[Value], g: i64) -> Value {
    Value::List(f.iter().step_by(g as usize).cloned().collect())
}

pub fn dup_deflate(ctx: &Ctx<'_>, f: &Value) -> Result<Value> {
    let it = items(ctx, f)?;
    let g = dup_factor(ctx, it)?;
    if g == 1 {
        return Ok(Value::Tuple(vec![int(1), f.clone()]));
    }
    Ok(Value::Tuple(vec![int(g), step(it, g)]))
}

fn deflation(terms: &[Terms], n: usize) -> Vec<i64> {
    let mut b = vec![0; n];
    for t in terms {
        for (m, _) in t {
            for (i, e) in m.iter().enumerate() {
                b[i] = igcd(b[i], *e);
            }
        }
    }
    b.into_iter().map(|x| if x == 0 { 1 } else { x }).collect()
}

fn deflate_terms(t: &Terms, b: &[i64]) -> Terms {
    t.iter()
        .map(|(m, c)| (m.iter().zip(b).map(|(a, b)| a / b).collect(), c.clone()))
        .collect()
}

pub fn dmp_deflate(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let n = (u + 1) as usize;
    if zero_p(ctx, f, u)? {
        return Ok(Value::Tuple(vec![monom(&vec![1; n]), f.clone()]));
    }
    let t = to_terms(ctx, f, u)?;
    let b = deflation(std::slice::from_ref(&t), n);
    if b.iter().all(|&x| x == 1) {
        return Ok(Value::Tuple(vec![monom(&b), f.clone()]));
    }
    let h = from_terms(ctx, &deflate_terms(&t, &b), u, &kzero(ctx, k)?)?;
    Ok(Value::Tuple(vec![monom(&b), h]))
}

pub fn dup_multi_deflate(ctx: &Ctx<'_>, polys: &Value) -> Result<Value> {
    let ps = items(ctx, polys)?;
    let mut gg = 0;
    for p in ps {
        let it = items(ctx, p)?;
        if it.len() <= 1 {
            return Ok(Value::Tuple(vec![int(1), polys.clone()]));
        }
        let g = dup_factor(ctx, it)?;
        if g == 1 {
            return Ok(Value::Tuple(vec![int(1), polys.clone()]));
        }
        gg = igcd(gg, g);
    }
    let hs = ps
        .iter()
        .map(|p| Ok(step(items(ctx, p)?, gg)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Tuple(vec![int(gg), Value::Tuple(hs)]))
}

pub fn dmp_multi_deflate(ctx: &Ctx<'_>, polys: &Value, u: i64, k: &Value) -> Result<Value> {
    if u == 0 {
        let r = dup_multi_deflate(ctx, polys)?;
        let Value::Tuple(mut r) = r else {
            unreachable!()
        };
        let h = r.pop().unwrap();
        let g = r.pop().unwrap();
        return Ok(Value::Tuple(vec![Value::Tuple(vec![g]), h]));
    }
    let n = (u + 1) as usize;
    let ps = items(ctx, polys)?;
    let mut ts = vec![];
    for p in ps {
        ts.push(if zero_p(ctx, p, u)? {
            vec![]
        } else {
            to_terms(ctx, p, u)?
        });
    }
    let b = deflation(&ts, n);
    if b.iter().all(|&x| x == 1) {
        return Ok(Value::Tuple(vec![monom(&b), polys.clone()]));
    }
    let kz = kzero(ctx, k)?;
    let hs = ts
        .iter()
        .map(|t| from_terms(ctx, &deflate_terms(t, &b), u, &kz))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Tuple(vec![monom(&b), Value::Tuple(hs)]))
}

pub fn dup_inflate(ctx: &Ctx<'_>, f: &Value, m: i64, k: &Value) -> Result<Value> {
    if m <= 0 {
        return Err(index_error(format!("'m' must be positive, got {m}")));
    }
    let it = items(ctx, f)?;
    if m == 1 || it.is_empty() {
        return Ok(f.clone());
    }
    let z = kzero(ctx, k)?;
    let mut out = vec![it[0].clone()];
    for c in &it[1..] {
        for _ in 1..m {
            out.push(z.clone());
        }
        out.push(c.clone());
    }
    Ok(Value::List(out))
}

/// `M[i]`, an `IndexError` past the end.
fn m_at(mm: &[i64], i: usize) -> Result<i64> {
    mm.get(i)
        .copied()
        .ok_or_else(|| index_error("tuple index out of range".into()))
}

fn rec_inflate(ctx: &Ctx<'_>, g: &Value, mm: &[i64], v: i64, i: usize, k: &Value) -> Result<Value> {
    if v == 0 {
        return dup_inflate(ctx, g, m_at(mm, i)?, k);
    }
    let mi = m_at(mm, i)?;
    if mi <= 0 {
        return Err(index_error(format!("all M[i] must be positive, got {mi}")));
    }
    let gs = items(ctx, g)?
        .iter()
        .map(|c| rec_inflate(ctx, c, mm, v - 1, i + 1, k))
        .collect::<Result<Vec<_>>>()?;
    let first = gs
        .first()
        .ok_or_else(|| index_error("list index out of range".into()))?;
    let mut out = vec![first.clone()];
    for c in &gs[1..] {
        for _ in 1..mi {
            out.push(zero(v - 1));
        }
        out.push(c.clone());
    }
    Ok(Value::List(out))
}

pub fn dmp_inflate(ctx: &Ctx<'_>, f: &Value, m: &Value, u: i64, k: &Value) -> Result<Value> {
    let mm = ints(ctx, m, "M")?;
    if u == 0 {
        return dup_inflate(ctx, f, m_at(&mm, 0)?, k);
    }
    if mm.iter().all(|&m| m == 1) {
        return Ok(f.clone());
    }
    rec_inflate(ctx, f, &mm, u, 0, k)
}

pub fn dup_terms_gcd(ctx: &Ctx<'_>, f: &Value) -> Result<Value> {
    let it = items(ctx, f)?;
    if it.is_empty() || truthy(ctx, it.last().unwrap())? {
        return Ok(Value::Tuple(vec![int(0), f.clone()]));
    }
    let mut i = 0;
    for c in it.iter().rev() {
        if truthy(ctx, c)? {
            break;
        }
        i += 1;
    }
    Ok(Value::Tuple(vec![
        int(i as i64),
        Value::List(it[..it.len() - i].to_vec()),
    ]))
}

pub fn dmp_terms_gcd(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let n = (u + 1) as usize;
    let tc = ground_tc(ctx, f, u, k)?;
    if truthy(ctx, &tc)? || zero_p(ctx, f, u)? {
        return Ok(Value::Tuple(vec![monom(&vec![0; n]), f.clone()]));
    }
    let t = to_terms(ctx, f, u)?;
    let g: Vec<i64> = (0..n)
        .map(|i| t.iter().map(|(m, _)| m[i]).min().unwrap_or(0))
        .collect();
    if g.iter().all(|&x| x == 0) {
        return Ok(Value::Tuple(vec![monom(&g), f.clone()]));
    }
    let h: Terms = t
        .into_iter()
        .map(|(m, c)| (m.iter().zip(&g).map(|(a, b)| a - b).collect(), c))
        .collect();
    Ok(Value::Tuple(vec![
        monom(&g),
        from_terms(ctx, &h, u, &kzero(ctx, k)?)?,
    ]))
}

use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn swap(ctx: &Ctx<'_>, f: &Value, i: &Value, j: &Value, u: i64, k: &Value) -> Result<Value> {
    use num_traits::ToPrimitive as _;
    let i = ctx.index_big(i, "i")?;
    let j = ctx.index_big(j, "j")?;
    let checked = |n: num_bigint::BigInt| {
        n.to_i64()
            .filter(|n| (0..=u).contains(n))
            .ok_or_else(|| index_error(format!("0 <= i < j <= {u} expected")))
    };
    let (i, j) = (checked(i)?, checked(j)?);
    if i == j {
        return Ok(f.clone());
    }
    let t: Terms = to_terms(ctx, f, u)?
        .into_iter()
        .map(|(mut m, c)| {
            m.swap(i as usize, j as usize);
            (m, c)
        })
        .collect();
    from_terms(ctx, &t, u, &kzero(ctx, k)?)
}

pub fn permute(ctx: &Ctx<'_>, f: &Value, p: &Value, u: i64, k: &Value) -> Result<Value> {
    let p = ints(ctx, p, "P")?;
    let mut t = vec![];
    for (m, c) in to_terms(ctx, f, u)? {
        let mut n = vec![0; m.len()];
        for (e, &q) in m.iter().zip(&p) {
            let slot = usize::try_from(q)
                .ok()
                .and_then(|q| n.get_mut(q))
                .ok_or_else(|| index_error("list assignment index out of range".into()))?;
            *slot = *e;
        }
        t.push((n, c));
    }
    from_terms(ctx, &t, u, &kzero(ctx, k)?)
}

pub fn exclude(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let unchanged = || Value::Tuple(vec![Value::List(vec![]), f.clone(), int(u)]);
    if u == 0 || ground_p(ctx, f, None, u)? {
        return Ok(unchanged());
    }
    let t = to_terms(ctx, f, u)?;
    let jj: Vec<usize> = (0..=u as usize)
        .filter(|&j| t.iter().all(|(m, _)| m[j] == 0))
        .collect();
    if jj.is_empty() {
        return Ok(unchanged());
    }
    let h: Terms = t
        .into_iter()
        .map(|(m, c)| {
            let m = m
                .into_iter()
                .enumerate()
                .filter(|(i, _)| !jj.contains(i))
                .map(|(_, e)| e)
                .collect();
            (m, c)
        })
        .collect();
    let v = u - jj.len() as i64;
    Ok(Value::Tuple(vec![
        Value::List(jj.iter().map(|&j| int(j as i64)).collect()),
        from_terms(ctx, &h, v, &kzero(ctx, k)?)?,
        int(v),
    ]))
}

pub fn include(ctx: &Ctx<'_>, f: &Value, j: &Value, u: i64, k: &Value) -> Result<Value> {
    let jj = ints(ctx, j, "J")?;
    if jj.is_empty() {
        return Ok(f.clone());
    }
    let mut t = vec![];
    for (mut m, c) in to_terms(ctx, f, u)? {
        for &j in &jj {
            let j = usize::try_from(j).unwrap_or(0).min(m.len());
            m.insert(j, 0);
        }
        t.push((m, c));
    }
    from_terms(ctx, &t, u + jj.len() as i64, &kzero(ctx, k)?)
}

fn poly_ring_of(k: &Dom) -> Result<std::sync::Arc<bela_polys::rings::PolyRing>> {
    match k {
        Dom::Poly(r) => Ok(r.clone()),
        _ => Err(NativeError::Core(Error::Type(
            "expected a polynomial ring".into(),
        ))),
    }
}

pub fn inject(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value, front: bool) -> Result<Value> {
    let kd = super::super::super::domains::dom(ctx, k)?;
    let r = poly_ring_of(&kd)?;
    let v = r.ngens() as i64 - 1;
    let mut h = vec![];
    for (fm, g) in to_terms(ctx, f, u)? {
        let Coef::Poly(g) = coef_in(ctx, &g, &kd)? else {
            return Err(NativeError::Core(Error::Type(
                "expected a polynomial ring element".into(),
            )));
        };
        for (gm, c) in g.ordered_terms() {
            let gm: Vec<i64> = gm.iter().map(|&e| e as i64).collect();
            let m = if front {
                [gm, fm.clone()].concat()
            } else {
                [fm.clone(), gm].concat()
            };
            h.push((m, Value::element(&r.dom, c)));
        }
    }
    let w = u + v + 1;
    Ok(Value::Tuple(vec![
        from_terms(ctx, &h, w, &Value::element(&r.dom, r.dom.zero()))?,
        int(w),
    ]))
}

pub fn eject(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value, front: bool) -> Result<Value> {
    let kd = super::super::super::domains::dom(ctx, k)?;
    let r = poly_ring_of(&kd)?;
    let n = r.ngens();
    let v = u - n as i64 + 1;
    if v < 1 {
        return Err(bela_core::Error::InvalidArgument("can't eject every generator".into()).into());
    }
    let mut h: Vec<(Vec<i64>, Ejected)> = vec![];
    for (m, c) in to_terms(ctx, f, u)? {
        let (gm, fm) = if front {
            (m[..n].to_vec(), m[n..].to_vec())
        } else {
            (m[m.len() - n..].to_vec(), m[..m.len() - n].to_vec())
        };
        let gm: Vec<usize> = gm.iter().map(|&e| e as usize).collect();
        let c = coef_in(ctx, &c, &r.dom)?;
        match h.iter_mut().find(|(x, _)| *x == fm) {
            Some(slot) => slot.1.push((gm, c)),
            None => h.push((fm, vec![(gm, c)])),
        }
    }
    let t: Terms = h
        .into_iter()
        .map(|(fm, g)| {
            let p = bela_polys::rings::SPoly::from_terms(&r, g);
            (fm, Value::element(&kd, Coef::Poly(std::sync::Arc::new(p))))
        })
        .collect();
    from_terms(ctx, &t, v - 1, &Value::element(&kd, kd.zero()))
}

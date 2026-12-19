use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `dmp_to_dict(f, u)` as `(monomial, coefficient)` pairs.
pub fn to_terms(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<Terms> {
    let it = items(ctx, f)?;
    let n = if u == 0 {
        it.len() as i64 - 1
    } else {
        degree(ctx, f, u)?.unwrap_or(-1)
    };
    let mut out = vec![];
    for k in 0..=n {
        let c = &it[(n - k) as usize];
        if u == 0 {
            if truthy(ctx, c)? {
                out.push((vec![k], c.clone()));
            }
        } else {
            for (mut m, c) in to_terms(ctx, c, u - 1)? {
                m.insert(0, k);
                out.push((m, c));
            }
        }
    }
    Ok(out)
}

/// `dmp_from_dict(f, u, K)` from `(monomial, coefficient)` pairs.
pub fn from_terms(ctx: &Ctx<'_>, terms: &[(Vec<i64>, Value)], u: i64, kz: &Value) -> Result<Value> {
    if terms.is_empty() {
        return Ok(if u == 0 { Value::List(vec![]) } else { zero(u) });
    }
    if u != 0 && terms.iter().any(|(m, _)| m.is_empty()) {
        // `monom[0]` of a monomial shorter than the level (`u < 0`).
        return Err(Error::Index("tuple index out of range".into()).into());
    }
    if u == 0 && terms.iter().all(|(m, _)| m.is_empty()) {
        return Err(Error::InvalidArgument(
            "not enough values to unpack (expected 1, got 0)".into(),
        )
        .into());
    }
    // (`dup_from_dict` looks up `(k,)` keys only: a `()` key is ignored.)
    let n = terms
        .iter()
        .filter_map(|(m, _)| m.first().copied())
        .max()
        .unwrap();
    let mut h = vec![];
    if u == 0 {
        for e in (0..=n).rev() {
            match terms.iter().rev().find(|(m, _)| m.first() == Some(&e)) {
                Some((_, c)) => h.push(c.clone()),
                None => h.push(kz.clone()),
            }
        }
        return strip0(ctx, &Value::List(h));
    }
    for e in (0..=n).rev() {
        let sub: Terms = terms
            .iter()
            .filter(|(m, _)| m[0] == e)
            .map(|(m, c)| (m[1..].to_vec(), c.clone()))
            .collect();
        h.push(if sub.is_empty() {
            zero(u - 1)
        } else {
            from_terms(ctx, &sub, u - 1, kz)?
        });
    }
    strip_u(ctx, &Value::List(h), u)
}

/// A dict of monomials (tuples, or integers for `dup`s) to coefficients.
pub fn dict_terms(ctx: &Ctx<'_>, d: &Value) -> Result<Terms> {
    let kv = if let Some(crate::context::Items::Mapping(kv)) = ctx.items(d)? {
        kv
    } else {
        // Source mappings need not be builtin dicts (PolyElement during
        // ownership migration, and caller mapping implementations). Consume
        // their ordinary items protocol rather than a storage-type profile.
        let items = crate::object::attr::call(ctx, d, "items", vec![])?;
        let iterator = crate::object::iter::of(ctx, &items)?;
        let mut entries = Vec::new();
        while let Some(pair) = ctx.host.next_object(&iterator)? {
            let [key, value] = crate::ops::polys::ddm_object10::unpack_shape(ctx, &pair)?;
            entries.push((key, value));
        }
        entries
    };
    let mut out = vec![];
    for (m, c) in kv {
        let m = match &m {
            Value::Tuple(xs) | Value::List(xs) => xs
                .iter()
                .map(|e| ctx.index(e, "monom"))
                .collect::<Result<Vec<_>>>()?,
            Value::Foreign(_) => match ctx.items(&m)? {
                Some(crate::Items::Sequence(xs)) => xs
                    .iter()
                    .map(|e| ctx.index(e, "monom"))
                    .collect::<Result<Vec<_>>>()?,
                _ => vec![ctx.index(&m, "monom")?],
            },
            m => vec![ctx.index(m, "monom")?],
        };
        out.push((m, c));
    }
    Ok(out)
}

fn terms_dict(terms: Terms) -> Value {
    Value::Dict(terms.into_iter().map(|(m, c)| (monom(&m), c)).collect())
}

fn rec_list_terms(ctx: &Ctx<'_>, g: &Value, v: i64, m: &[i64], out: &mut Terms) -> Result<()> {
    let d = degree(ctx, g, v)?.unwrap_or(-1);
    for (i, c) in items(ctx, g)?.iter().enumerate() {
        let mut m = m.to_vec();
        m.push(d - i as i64);
        if v == 0 {
            if truthy(ctx, c)? {
                out.push((m, c.clone()));
            }
        } else {
            rec_list_terms(ctx, c, v - 1, &m, out)?;
        }
    }
    Ok(())
}

pub fn list_terms(
    ctx: &Ctx<'_>,
    f: &Value,
    u: i64,
    k: &Value,
    order: Option<Value>,
) -> Result<Value> {
    let mut terms = vec![];
    rec_list_terms(ctx, f, u, &[], &mut terms)?;
    if terms.is_empty() {
        let m = monom(&vec![0; (u + 1).max(0) as usize]);
        return Ok(Value::List(vec![Value::Tuple(vec![m, kzero(ctx, k)?])]));
    }
    if let Some(o) = order {
        let o = super::super::super::domains::order_of(ctx, &o)?;
        let key = |m: &[i64]| o.key(&m.iter().map(|&e| e.max(0) as usize).collect::<Vec<_>>());
        terms.sort_by_key(|(m, _)| std::cmp::Reverse(key(m)));
    }
    Ok(Value::List(
        terms
            .into_iter()
            .map(|(m, c)| Value::Tuple(vec![monom(&m), c]))
            .collect(),
    ))
}

// --- dicts, permutations, injections ---

pub fn to_dict(ctx: &Ctx<'_>, f: &Value, u: i64, k: Option<Value>, z: bool) -> Result<Value> {
    if u < 0 {
        // A zero-generator parent's dense level is -1. Source dmp_to_dict
        // never reaches its scalar base case at a negative level: nested empty
        // lists yield {}, while a scalar is tested with len(), not the strict
        // mathematical list decoder. Retain both zero probes and reverse-index
        // recursion, including effects on caller-defined sequences.
        fn zero_probe(ctx: &Ctx<'_>, value: &Value) -> Result<()> {
            let mut value = value.clone();
            while crate::object::slot::len(ctx, &value)? == 1 {
                ctx.host.check_runtime_signals()?;
                value = crate::object::slot::get_item(ctx, &value, &Value::int(0))?;
            }
            Ok(())
        }
        fn negative(ctx: &Ctx<'_>, value: &Value) -> Result<()> {
            zero_probe(ctx, value)?;
            zero_probe(ctx, value)?;
            let length = crate::object::slot::len(ctx, value)?;
            for index in (0..length).rev() {
                let child =
                    crate::object::slot::get_item(ctx, value, &Value::int_u64(index as u64))?;
                negative(ctx, &child)?;
            }
            Ok(())
        }
        negative(ctx, f)?;
        return Ok(Value::Dict(vec![]));
    }
    if z && zero_p(ctx, f, u)? {
        let m = vec![0; (u + 1).max(0) as usize];
        let kz = match k {
            Some(k) => kzero(ctx, &k)?,
            None => return Err(none_zero()),
        };
        return Ok(terms_dict(vec![(m, kz)]));
    }
    Ok(terms_dict(to_terms(ctx, f, u)?))
}

fn none_zero() -> NativeError {
    NativeError::Core(Error::Attribute(
        "'NoneType' object has no attribute 'zero'".into(),
    ))
}

pub fn to_raw_dict(ctx: &Ctx<'_>, f: &Value, k: Option<Value>, z: bool) -> Result<Value> {
    if items(ctx, f)?.is_empty() && z {
        let kz = match k {
            Some(k) => kzero(ctx, &k)?,
            None => return Err(none_zero()),
        };
        return Ok(Value::Dict(vec![(int(0), kz)]));
    }
    Ok(Value::Dict(
        to_terms(ctx, f, 0)?
            .into_iter()
            .map(|(m, c)| (int(m[0]), c))
            .collect(),
    ))
}

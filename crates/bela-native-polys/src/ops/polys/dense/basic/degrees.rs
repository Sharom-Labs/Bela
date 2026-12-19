use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn rec_degree_in(ctx: &Ctx<'_>, g: &Value, v: i64, i: i64, j: i64) -> Result<Option<i64>> {
    if i == j {
        return degree(ctx, g, v);
    }
    let mut best: Option<i64> = None;
    for c in items(ctx, g)? {
        let d = rec_degree_in(ctx, c, v - 1, i + 1, j)?;
        if d > best {
            best = d;
        }
    }
    Ok(best)
}

pub fn degree_in(ctx: &Ctx<'_>, f: &Value, j: i64, u: i64) -> Result<Value> {
    if j == 0 {
        return Ok(deg(degree(ctx, f, u)?));
    }
    if j < 0 || j > u {
        return Err(index_error(format!("0 <= j <= {u} expected, got {j}")));
    }
    Ok(deg(rec_degree_in(ctx, f, u, 0, j)?))
}

fn rec_degree_list(
    ctx: &Ctx<'_>,
    g: &Value,
    v: i64,
    i: usize,
    degs: &mut [Option<i64>],
) -> Result<()> {
    // `degs[i] = max(degs[i], ...)`: no slot for u < 0.
    if i >= degs.len() {
        return Err(index_error("list index out of range".into()));
    }
    let d = degree(ctx, g, v)?;
    if d > degs[i] {
        degs[i] = d;
    }
    if v > 0 {
        for c in items(ctx, g)? {
            rec_degree_list(ctx, c, v - 1, i + 1, degs)?;
        }
    }
    Ok(())
}

pub fn degree_list(ctx: &Ctx<'_>, f: &Value, u: i64) -> Result<Value> {
    let mut degs = vec![None; (u + 1).max(0) as usize];
    rec_degree_list(ctx, f, u, 0, &mut degs)?;
    Ok(Value::Tuple(degs.into_iter().map(deg).collect()))
}

use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn linear(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hx, hy, func) = (&d.x, &d.y, &d.h, &d.hx, &d.hy, &d.func);
    // `[next(symbols) for _ in islice(symbols, 6)]` takes every other one
    let cs: Vec<Expr> = (0..6)
        .map(|i| c.dummy(Some(&format!("c{}", 2 * i + 1)), &[], None))
        .collect::<R<Vec<_>>>()?;
    let (c0, c1, c2, c3, c4, c5) = (&cs[0], &cs[1], &cs[2], &cs[3], &cs[4], &cs[5]);
    let pde = add(
        c,
        vec![
            c3.clone(),
            m2(c, &sub(c, c4, c0), h),
            neg(
                c,
                &m2(c, &add(c, vec![m2(c, c0, x), m2(c, c1, y), c2.clone()]), hx),
            ),
            neg(
                c,
                &m2(c, &add(c, vec![m2(c, c3, x), m2(c, c4, y), c5.clone()]), hy),
            ),
            neg(c, &m2(c, c1, &powi(c, h, 2))),
        ],
    );
    let (pde, _) = numer_denom(c, &pde);
    let pde = powsimp(c, &expand(c, &pde)?);
    let mut coeffdict: Vec<(Expr, Expr)> = vec![];
    let addto =
        |d: &mut Vec<(Expr, Expr)>, k: Expr, v: Expr| match d.iter_mut().find(|(a, _)| *a == k) {
            Some(e) => e.1 = a2(c, &e.1, &v),
            None => d.push((k, v)),
        };
    if is_add(&pde) {
        for term in args(&pde) {
            if is_mul(&term) {
                let rem = mul(
                    c,
                    args(&term)
                        .into_iter()
                        .filter(|m| !has(m, x) && !has(m, y))
                        .collect(),
                );
                let xypart = div(c, &term, &rem);
                addto(&mut coeffdict, xypart, rem);
            } else {
                addto(&mut coeffdict, term, c.one());
            }
        }
    }
    let sollist: Vec<Expr> = coeffdict.into_iter().map(|(_, v)| v).collect();
    let soldict = match c.solve(sollist, false, cs.clone(), true, SolveFlags::default()) {
        Ok(SolveOutput::Dict(d)) => d,
        Ok(SolveOutput::Dicts(ds)) => ds.into_iter().next().unwrap_or_default(),
        Ok(SolveOutput::Tuples(ts)) => ts
            .into_iter()
            .next()
            .map(|t| cs.iter().cloned().zip(t).collect())
            .unwrap_or_default(),
        Ok(_) | Err(crate::Error::NotImplemented(_)) => vec![],
        Err(e) => return Err(e),
    };
    if soldict.is_empty() || !soldict.iter().any(|(_, v)| !v.is_zero()) {
        return Ok(None);
    }
    let onedict: Vec<(Expr, Expr)> = cs.iter().map(|s| (s.clone(), c.one())).collect();
    let xival = add(c, vec![m2(c, c0, x), m2(c, c1, func), c2.clone()]);
    let etaval = add(c, vec![m2(c, c3, x), m2(c, c4, func), c5.clone()]);
    let xival = subs_dict(c, &subs_dict(c, &xival, &soldict)?, &onedict)?;
    let etaval = subs_dict(c, &subs_dict(c, &etaval, &soldict)?, &onedict)?;
    Ok(Some(vec![(xival, etaval)]))
}

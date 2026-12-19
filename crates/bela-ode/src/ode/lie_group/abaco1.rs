use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn abaco1_simple(c: &Context, d: &LieData, comp: bool) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hx, hy, func) = (&d.x, &d.y, &d.h, &d.hx, &d.hy, &d.func);
    let mut xieta = vec![];
    if !has_free(c, hy, y) {
        if let Some(i) = try_integrate(c, hy, x)? {
            let inf = (c.zero(), exp(c, &i)?);
            if !comp {
                return Ok(Some(vec![inf]));
            }
            push_inf(&mut xieta, inf);
        }
    }
    let factor = div(c, hy, h);
    if !has_free(c, &factor, x) {
        if let Some(i) = try_integrate(c, &factor, y)? {
            let fy = exp(c, &i)?;
            let inf = (c.zero(), subs(c, &fy, y, func)?);
            if !comp {
                return Ok(Some(vec![inf]));
            }
            push_inf(&mut xieta, inf);
        }
    }
    let factor = div(c, &neg(c, hx), h);
    if !has_free(c, &factor, y) {
        if let Some(i) = try_integrate(c, &factor, x)? {
            let inf = (exp(c, &i)?, c.zero());
            if !comp {
                return Ok(Some(vec![inf]));
            }
            push_inf(&mut xieta, inf);
        }
    }
    let factor = div(c, &neg(c, hx), &powi(c, h, 2));
    if !has_free(c, &factor, x) {
        if let Some(i) = try_integrate(c, &factor, y)? {
            let fy = exp(c, &i)?;
            let inf = (subs(c, &fy, y, func)?, c.zero());
            if !comp {
                return Ok(Some(vec![inf]));
            }
            push_inf(&mut xieta, inf);
        }
    }
    Ok((!xieta.is_empty()).then_some(xieta))
}

pub(super) fn abaco1_product(c: &Context, d: &LieData, comp: bool) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hinv, func) = (&d.x, &d.y, &d.h, &d.hinv, &d.func);
    let mut xieta = vec![];
    let xy = [x.clone(), y.clone()];
    let e = div(c, &diff(c, &diff(c, &log(c, h)?, y)?, x)?, &powi(c, h, 2));
    if let Some(inf) = separatevars_dict(c, &e, &xy)? {
        if nonzero(&inf[2]) {
            let fx = inf[0].clone();
            let gy = simplify(c, &m2(c, &fx, &diff(c, &powi(c, &m2(c, &fx, h), -1), x)?))?;
            if !has_free(c, &gy, x) {
                let gy = exp(c, &integrate(c, &gy, y)?)?;
                let inf = (subs(c, &m2(c, &fx, &gy), y, func)?, c.zero());
                if !comp {
                    return Ok(Some(vec![inf]));
                }
                push_inf(&mut xieta, inf);
            }
        }
    }
    let u1 = dummy(c, "u1");
    let e = div(
        c,
        &diff(c, &diff(c, &log(c, hinv)?, y)?, x)?,
        &powi(c, hinv, 2),
    );
    if let Some(inf) = separatevars_dict(c, &e, &xy)? {
        if nonzero(&inf[2]) {
            let fx = inf[0].clone();
            let gy = simplify(
                c,
                &m2(c, &fx, &diff(c, &powi(c, &m2(c, &fx, hinv), -1), x)?),
            )?;
            if !has_free(c, &gy, x) {
                let gy = exp(c, &integrate(c, &gy, y)?)?;
                let etaval = m2(c, &fx, &gy);
                let etaval = subs(
                    c,
                    &subs_seq(
                        c,
                        &etaval,
                        &[(x.clone(), u1.clone()), (y.clone(), x.clone())],
                    )?,
                    &u1,
                    y,
                )?;
                let inf = (c.zero(), subs(c, &etaval, y, func)?);
                if !comp {
                    return Ok(Some(vec![inf]));
                }
                push_inf(&mut xieta, inf);
            }
        }
    }
    Ok((!xieta.is_empty()).then_some(xieta))
}

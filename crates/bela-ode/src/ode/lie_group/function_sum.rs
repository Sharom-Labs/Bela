use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn function_sum(c: &Context, d: &LieData, comp: bool) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hinv, func) = (&d.x, &d.y, &d.h, &d.hinv, &d.func);
    let mut xieta = vec![];
    for odefac in [h, hinv] {
        let factor = m2(c, odefac, &diffn(c, &powi(c, odefac, -1), x, 2)?);
        let e = diff(c, &powi(c, &factor, -1), y)?;
        let sep = separatevars_dict(c, &e, &[x.clone(), y.clone()])?;
        if let Some(sep) = sep {
            if nonzero(&sep[2]) && has(&sep[0], x) && has(&sep[1], y) {
                let k = dummy(c, "k");
                let Some(iy) = try_integrate(c, &sep[1], y)? else {
                    continue;
                };
                let mut gy = m2(c, &k, &iy);
                let fdd = powi(
                    c,
                    &mul(c, vec![k.clone(), sep[0].clone(), sep[2].clone()]),
                    -1,
                );
                let mut fx = simplify(c, &sub(c, &div(c, &fdd, &factor), &gy))?;
                let check = simplify(c, &sub(c, &diffn(c, &fx, x, 2)?, &fdd))?;
                if nonzero(&fx) {
                    if check.is_zero() {
                        fx = subs(c, &fx, &k, &c.one())?;
                        gy = div(c, &gy, &k);
                    } else {
                        let sol = solve_list(c, &check, &k, SolveFlags::default())?;
                        if let Some(sol) = sol.into_iter().next() {
                            fx = subs(c, &fx, &k, &sol)?;
                            gy = m2(c, &div(c, &gy, &k), &sol);
                        } else {
                            continue;
                        }
                    }
                    if odefac == hinv {
                        fx = subs(c, &fx, x, y)?;
                        gy = subs(c, &gy, y, x)?;
                    }
                    let mut etaval = c.factor_terms(&a2(c, &fx, &gy), false, false, true);
                    if is_mul(&etaval) {
                        etaval = mul(
                            c,
                            args(&etaval)
                                .into_iter()
                                .filter(|a| has(a, x) || has(a, y))
                                .collect(),
                        );
                    }
                    let inf = if odefac == hinv {
                        (c.zero(), subs(c, &etaval, y, func)?)
                    } else {
                        (subs(c, &etaval, y, func)?, c.zero())
                    };
                    if !comp {
                        return Ok(Some(vec![inf]));
                    }
                    xieta.push(inf);
                }
            }
        }
        if !xieta.is_empty() {
            return Ok(Some(xieta));
        }
    }
    Ok(None)
}

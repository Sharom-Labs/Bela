use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn is_rational_function(c: &Context, e: &Expr) -> bool {
    c.is_expr_kind(e, &[], ExprKind::RationalFunction) == Some(true)
}

/// `Poly(e, x, y).total_degree()`.
fn total_degree(c: &Context, e: &Expr, x: &Expr, y: &Expr) -> Result<usize> {
    let p = c.poly_new(e, &[x.clone(), y.clone()], None)?;
    Ok(c.poly_as_dict(&p)
        .iter()
        .map(|(m, _)| m.iter().sum::<usize>())
        .max()
        .unwrap_or(0))
}

/// The coefficients of `Poly(e, x, y).as_dict()` (in that dict's order).
fn poly_coeffs(c: &Context, e: &Expr, x: &Expr, y: &Expr) -> Result<Vec<Expr>> {
    let p = c.poly_new(e, &[x.clone(), y.clone()], None)?;
    Ok(c.poly_as_dict(&p).into_iter().map(|(_, v)| v).collect())
}

/// `solve(eqs, *syms)` as one dict (the first of a list), or `None`.
fn solve_first_dict(
    c: &Context,
    eqs: Vec<Expr>,
    syms: Vec<Expr>,
) -> Result<Option<Vec<(Expr, Expr)>>> {
    let ordered = syms.len() > 1;
    match c.solve(eqs, false, syms.clone(), ordered, SolveFlags::default()) {
        Ok(SolveOutput::Dict(d)) => Ok(Some(d)),
        Ok(SolveOutput::Dicts(ds)) => Ok(ds.into_iter().next()),
        Ok(SolveOutput::Tuples(ts)) => Ok(ts
            .into_iter()
            .next()
            .map(|t| syms.iter().cloned().zip(t).collect())),
        Ok(SolveOutput::Exprs(v)) if syms.len() == 1 => {
            Ok(v.into_iter().next().map(|e| vec![(syms[0].clone(), e)]))
        }
        Ok(_) | Err(Error::NotImplemented(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub(super) fn bivariate(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hx, hy, func) = (&d.x, &d.y, &d.h, &d.hx, &d.hy, &d.func);
    if !is_rational_function(c, h) {
        return Ok(None);
    }
    let names = ["etax", "etay", "etad", "xix", "xiy", "xid"];
    let s: Vec<Expr> = names.iter().map(|n| symbol(c, n)).collect();
    let (etax, etay, etad, xix, xiy, xid) = (&s[0], &s[1], &s[2], &s[3], &s[4], &s[5]);
    let ipde = add(
        c,
        vec![
            etax.clone(),
            m2(c, &sub(c, etay, xix), h),
            neg(c, &m2(c, xiy, &powi(c, h, 2))),
            neg(c, &m2(c, xid, hx)),
            neg(c, &m2(c, etad, hy)),
        ],
    );
    let (num, _) = numer_denom(c, &cancel(c, &ipde)?);
    let deg = total_degree(c, &num, x, y)?;
    let detah = FunctionHead::undefined("deta", &[])?;
    let dxih = FunctionHead::undefined("dxi", &[])?;
    let deta = apply(c, &detah, &[x.clone(), y.clone()])?;
    let dxi = apply(c, &dxih, &[x.clone(), y.clone()])?;
    let ipde = add(
        c,
        vec![
            diff(c, &deta, x)?,
            m2(c, &sub(c, &diff(c, &deta, y)?, &diff(c, &dxi, x)?), h),
            neg(c, &m2(c, &diff(c, &dxi, y)?, &powi(c, h, 2))),
            neg(c, &m2(c, &dxi, hx)),
            neg(c, &m2(c, &deta, hy)),
        ],
    );
    // The same with the factors of dxi and deta, and of their derivatives.
    let condition = vec![
        [neg(c, hx), neg(c, h), neg(c, &powi(c, h, 2))],
        [neg(c, hy), c.one(), h.clone()],
    ];
    if refute::only_zero_solves(c, &condition, deg, x, y) {
        return Ok(None);
    }
    let mut xieq = symbol(c, "xi0");
    let mut etaeq = symbol(c, "eta0");
    for i in 0..=deg {
        // Each polynomial ansatz has its own determining equations.
        let mut polyy: Option<Vec<Expr>> = None;
        if i > 0 {
            let mut xs = vec![];
            let mut es = vec![];
            for power in 0..=i {
                let mono = m2(
                    c,
                    &powi(c, x, power as i64),
                    &powi(c, y, (i - power) as i64),
                );
                xs.push(m2(
                    c,
                    &symbol(c, &format!("xi_{}_{}", power, i - power)),
                    &mono,
                ));
                es.push(m2(
                    c,
                    &symbol(c, &format!("eta_{}_{}", power, i - power)),
                    &mono,
                ));
            }
            xieq = a2(c, &xieq, &add(c, xs));
            etaeq = a2(c, &etaeq, &add(c, es));
        }
        if i < deg && refute::only_zero_solves(c, &condition, i, x, y) {
            continue;
        }
        let substituted = doit(
            c,
            &subs_dict(
                c,
                &ipde,
                &[(dxi.clone(), xieq.clone()), (deta.clone(), etaeq.clone())],
            )?,
        )?;
        let (pden, _) = numer_denom(c, &substituted);
        let pden = expand(c, &pden)?;
        if c.is_expr_kind(&pden, &[x.clone(), y.clone()], ExprKind::Polynomial) == Some(true)
            && is_add(&pden)
        {
            polyy = Some(poly_coeffs(c, &pden, x, y)?);
        }
        if let Some(pv) = polyy.clone().filter(|p| !p.is_empty()) {
            let mut symset: Vec<Expr> = free(c, &xieq)
                .into_iter()
                .chain(free(c, &etaeq))
                .filter(|s| s != x && s != y)
                .collect();
            crate::order::ordered(&mut symset);
            symset.dedup();
            let Some(soldict) = solve_first_dict(c, pv, symset.clone())? else {
                continue;
            };
            if soldict.iter().any(|(_, v)| !v.is_zero()) {
                let xired = subs_dict(c, &xieq, &soldict)?;
                let etared = subs_dict(c, &etaeq, &soldict)?;
                let ones: Vec<(Expr, Expr)> = symset.iter().map(|s| (s.clone(), c.one())).collect();
                let inf = (
                    subs(c, &subs_dict(c, &xired, &ones)?, y, func)?,
                    subs(c, &subs_dict(c, &etared, &ones)?, y, func)?,
                );
                return Ok(Some(vec![inf]));
            }
        }
    }
    Ok(None)
}

pub(super) fn chi(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hy, func) = (&d.x, &d.y, &d.h, &d.hy, &d.func);
    if !is_rational_function(c, h) {
        return Ok(None);
    }
    let schi = symbol(c, "schi");
    let schix = symbol(c, "schix");
    let schiy = symbol(c, "schiy");
    let cpde = add(c, vec![schix, m2(c, h, &schiy), neg(c, &m2(c, hy, &schi))]);
    let (num, _) = numer_denom(c, &cancel(c, &cpde)?);
    let deg = total_degree(c, &num, x, y)?;
    let chih = FunctionHead::undefined("chi", &[])?;
    let chif = apply(c, &chih, &[x.clone(), y.clone()])?;
    let cpde = add(
        c,
        vec![
            diff(c, &chif, x)?,
            m2(c, h, &diff(c, &chif, y)?),
            neg(c, &m2(c, hy, &chif)),
        ],
    );
    let condition = vec![[neg(c, hy), c.one(), h.clone()]];
    if refute::only_zero_solves(c, &condition, deg, x, y) {
        return Ok(None);
    }
    let mut chieq = symbol(c, "chi");
    for i in 1..=deg {
        let mut xs = vec![];
        for power in 0..=i {
            let mono = m2(
                c,
                &powi(c, x, power as i64),
                &powi(c, y, (i - power) as i64),
            );
            xs.push(m2(
                c,
                &symbol(c, &format!("chi_{}_{}", power, i - power)),
                &mono,
            ));
        }
        chieq = a2(c, &chieq, &add(c, xs));
        if i < deg && refute::only_zero_solves(c, &condition, i, x, y) {
            continue;
        }
        let sub_ = doit(c, &subs_dict(c, &cpde, &[(chif.clone(), chieq.clone())])?)?;
        let (cnum, _) = numer_denom(c, &cancel(c, &sub_)?);
        let cnum = expand(c, &cnum)?;
        if c.is_expr_kind(&cnum, &[x.clone(), y.clone()], ExprKind::Polynomial) == Some(true)
            && is_add(&cnum)
        {
            let cpoly = poly_coeffs(c, &cnum, x, y)?;
            if !cpoly.is_empty() {
                let mut solsyms: Vec<Expr> = free(c, &chieq)
                    .into_iter()
                    .filter(|s| s != x && s != y)
                    .collect();
                crate::order::ordered(&mut solsyms);
                let Some(soldict) = solve_first_dict(c, cpoly, solsyms.clone())? else {
                    continue;
                };
                if soldict.iter().any(|(_, v)| !v.is_zero()) {
                    let ch = subs_dict(c, &chieq, &soldict)?;
                    let ones: Vec<(Expr, Expr)> =
                        solsyms.iter().map(|s| (s.clone(), c.one())).collect();
                    let ch = subs_dict(c, &ch, &ones)?;
                    let (xic, etac) = poly_div(c, &ch, h, x, y)?;
                    let inf = (neg(c, &subs(c, &xic, y, func)?), subs(c, &etac, y, func)?);
                    return Ok(Some(vec![inf]));
                }
            }
        }
    }
    Ok(None)
}

/// `div(f, g)` of two expressions (`Poly.div` with `auto=True` over their
/// generators): `(quotient, remainder)`.
fn poly_div(c: &Context, f: &Expr, g: &Expr, _x: &Expr, _y: &Expr) -> Result<(Expr, Expr)> {
    let polys = match c.parallel_poly_from_expr(&[f.clone(), g.clone()], &[])? {
        Ok(p) => p,
        Err(_) => {
            return Err(Error::Polynomial(
                "div(f, g) failed without generators".into(),
            ));
        }
    };
    let (fp, gp) = (&polys[0], &polys[1]);
    let ring = !fp.dom.is_field();
    let (fp, gp) = if ring {
        (c.poly_to_field(fp)?, c.poly_to_field(gp)?)
    } else {
        (fp.clone(), gp.clone())
    };
    let (mut q, mut r) = c.poly_div(&fp, &gp)?;
    if ring {
        if let Ok(q2) = c.poly_to_ring(&q) {
            if let Ok(r2) = c.poly_to_ring(&r) {
                q = q2;
                r = r2;
            }
        }
    }
    Ok((c.poly_as_expr(&q), c.poly_as_expr(&r)))
}

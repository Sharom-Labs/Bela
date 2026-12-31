use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// Whether `g_y/g_yy` depends on `x` or `y`, and the quotient of its
/// derivatives on `y`: then `g` has no symmetry of the form that
/// [`abaco2_similar`] looks for.
fn has_no_similar(c: &Context, g: &Expr, x: &Expr, y: &Expr) -> Result<bool> {
    let first = diff(c, g, y)?;
    let second = diff(c, &first, y)?;
    // The derivatives of the factor, times the square of the second one.
    let along = |v: &Expr| -> Result<Expr> {
        let change = m2(c, &first, &diff(c, &second, v)?);
        Ok(sub(c, &m2(c, &diff(c, &first, v)?, &second), &change))
    };
    let (by_x, by_y) = (along(x)?, along(y)?);
    Ok(refute::is_not_zero(c, &by_y, x, y) && refute::quotient_depends_on(c, &by_x, &by_y, x, y)?)
}

pub(super) fn abaco2_similar(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    if !has_no_similar(c, &d.h, &d.x, &d.y)?
        && let Some(found) = similar_in_y(c, d)?
    {
        return Ok(Some(found));
    }
    if has_no_similar(c, &d.hinv, &d.x, &d.y)? {
        return Ok(None);
    }
    similar_in_x(c, d)
}

/// `A + B*exp(y/C)` with functions of `x`.
fn exponential_in(
    c: &Context,
    target: &Expr,
    x: &Expr,
    y: &Expr,
) -> Result<Option<(Expr, Expr, Expr)>> {
    let a = wild(c, "A", std::slice::from_ref(y))?;
    let b = wild(c, "B", std::slice::from_ref(y))?;
    let cw = wild(c, "C", &[x.clone(), y.clone()])?;
    let pat = a2(c, &a, &m2(c, &b, &exp(c, &div(c, y, &cw))?));
    Ok(mtch(c, target, &pat)?.map(|m| (get0(c, &m, &a), get0(c, &m, &b), get0(c, &m, &cw))))
}

fn similar_in_y(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hx, hy) = (&d.x, &d.y, &d.h, &d.hx, &d.hy);
    let factor = cancel(c, &div(c, &diff(c, h, y)?, &diffn(c, h, y, 2)?))?;
    let factorx = diff(c, &factor, x)?;
    let factory = diff(c, &factor, y)?;
    if !has(&factor, x) && !has(&factor, y) {
        if let Some((ma, mb, mc)) = exponential_in(c, h, x, y)? {
            if !mb.is_zero() && !mc.is_zero() {
                if let Some(i) = try_integrate(c, &div(c, &ma, &mc), x)? {
                    let tau = div(c, &exp(c, &neg(c, &i))?, &mb);
                    let gx = m2(c, &ma, &tau);
                    return Ok(Some(vec![(tau, gx)]));
                }
            }
        }
    } else {
        let gamma = cancel(c, &div(c, &factorx, &factory))?;
        if !has(&gamma, y) {
            let tauint = cancel(
                c,
                &div(
                    c,
                    &sub(c, &sub(c, &m2(c, &gamma, hy), &diff(c, &gamma, x)?), hx),
                    &a2(c, h, &gamma),
                ),
            )?;
            if !has(&tauint, y) {
                if let Some(i) = try_integrate(c, &tauint, x)? {
                    let tau = exp(c, &i)?;
                    let gx = m2(c, &neg(c, &tau), &gamma);
                    return Ok(Some(vec![(tau, gx)]));
                }
            }
        }
    }
    Ok(None)
}

fn similar_in_x(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, hinv, func) = (&d.x, &d.y, &d.hinv, &d.func);
    let factor = cancel(c, &div(c, &diff(c, hinv, y)?, &diffn(c, hinv, y, 2)?))?;
    let factorx = diff(c, &factor, x)?;
    let factory = diff(c, &factor, y)?;
    if !has(&factor, x) && !has(&factor, y) {
        if let Some((ma, mb, mc)) = exponential_in(c, hinv, x, y)? {
            if !mb.is_zero() && !mc.is_zero() {
                if let Some(i) = try_integrate(c, &div(c, &ma, &mc), x)? {
                    let tau = div(c, &exp(c, &neg(c, &i))?, &mb);
                    let gx = m2(c, &ma, &tau);
                    return Ok(Some(vec![(
                        subs(c, &gx, x, func)?,
                        subs(c, &tau, x, func)?,
                    )]));
                }
            }
        }
    } else {
        let gamma = cancel(c, &div(c, &factorx, &factory))?;
        if !has(&gamma, y) {
            let tauint = cancel(
                c,
                &div(
                    c,
                    &sub(
                        c,
                        &sub(c, &m2(c, &gamma, &diff(c, hinv, y)?), &diff(c, &gamma, x)?),
                        &diff(c, hinv, x)?,
                    ),
                    &a2(c, hinv, &gamma),
                ),
            )?;
            if !has(&tauint, y) {
                if let Some(i) = try_integrate(c, &tauint, x)? {
                    let tau = exp(c, &i)?;
                    let gx = m2(c, &neg(c, &tau), &gamma);
                    return Ok(Some(vec![(
                        subs(c, &gx, x, func)?,
                        subs(c, &tau, x, func)?,
                    )]));
                }
            }
        }
    }
    Ok(None)
}

pub(super) fn abaco2_unique_unknown(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, h, hx, hy, func) = (&d.x, &d.y, &d.h, &d.hx, &d.hy, &d.func);
    let mut funclist = vec![];
    for atom in atoms_where(h, |n| is_pow(n) || is_func(n, crate::expr::Func::Exp)) {
        let (base, ex) = base_exp(c, &atom);
        if has(&base, x) && has(&base, y) && !is_integer_lit(&ex) {
            funclist.push(atom);
        }
    }
    for function in applied_undefs(h) {
        let syms = free(c, &function);
        if syms.contains(x) && syms.contains(y) {
            funclist.push(function);
        }
    }
    for f in funclist {
        let frac = cancel(c, &div(c, &diff(c, &f, y)?, &diff(c, &f, x)?))?;
        let sep = separatevars_dict(c, &frac, &[x.clone(), y.clone()])?;
        if let Some(sep) = sep.filter(|s| nonzero(&s[2])) {
            let xitry1 = sep[0].clone();
            let etatry1 = div(c, &int(c, -1), &m2(c, &sep[1], &sep[2]));
            let pde1 = add(
                c,
                vec![
                    m2(c, &diff(c, &etatry1, y)?, h),
                    neg(c, &m2(c, &diff(c, &xitry1, x)?, h)),
                    neg(c, &m2(c, &xitry1, hx)),
                    neg(c, &m2(c, &etatry1, hy)),
                ],
            );
            if simplify(c, &pde1)?.is_zero() {
                return Ok(Some(vec![(xitry1, subs(c, &etatry1, y, func)?)]));
            }
            let xitry2 = powi(c, &etatry1, -1);
            let etatry2 = powi(c, &xitry1, -1);
            let pde2 = add(
                c,
                vec![
                    diff(c, &etatry2, x)?,
                    neg(c, &m2(c, &diff(c, &xitry2, y)?, &powi(c, h, 2))),
                    neg(c, &m2(c, &xitry2, hx)),
                    neg(c, &m2(c, &etatry2, hy)),
                ],
            );
            if simplify(c, &expand(c, &pde2)?)?.is_zero() {
                return Ok(Some(vec![(subs(c, &xitry2, y, func)?, etatry2)]));
            }
        } else {
            let etatry = div(c, &int(c, -1), &frac);
            let pde = add(
                c,
                vec![
                    diff(c, &etatry, x)?,
                    m2(c, &diff(c, &etatry, y)?, h),
                    neg(c, hx),
                    neg(c, &m2(c, &etatry, hy)),
                ],
            );
            if simplify(c, &pde)?.is_zero() {
                return Ok(Some(vec![(c.one(), subs(c, &etatry, y, func)?)]));
            }
            let xitry = neg(c, &frac);
            let pde = add(
                c,
                vec![
                    neg(c, &m2(c, &diff(c, &xitry, x)?, h)),
                    neg(c, &m2(c, &diff(c, &xitry, y)?, &powi(c, h, 2))),
                    neg(c, &m2(c, &xitry, hx)),
                    neg(c, hy),
                ],
            );
            if simplify(c, &expand(c, &pde)?)?.is_zero() {
                return Ok(Some(vec![(subs(c, &xitry, y, func)?, c.one())]));
            }
        }
    }
    Ok(None)
}

pub(super) fn abaco2_unique_general(c: &Context, d: &LieData) -> Result<Option<Vec<Inf>>> {
    let (x, y, hx, hy, func) = (&d.x, &d.y, &d.hx, &d.hy, &d.func);
    let a = diff(c, hx, y)?;
    let b = a2(c, &diff(c, hy, y)?, &powi(c, hy, 2));
    let cc = sub(c, &diff(c, hx, x)?, &powi(c, hx, 2));
    if a.is_zero() || b.is_zero() || cc.is_zero() {
        return Ok(None);
    }
    let ax = diff(c, &a, x)?;
    let ay = diff(c, &a, y)?;
    let axy = diff(c, &ax, y)?;
    let axx = diff(c, &ax, x)?;
    let ayy = diff(c, &ay, y)?;
    let two = int(c, 2);
    let three = int(c, 3);
    let mixed = add(
        c,
        vec![
            m2(c, &two, &axy),
            m2(c, hx, &ay),
            neg(c, &m2(c, &ax, hy)),
            m2(c, &a2(c, &m2(c, hx, hy), &m2(c, &two, &a)), &a),
        ],
    );
    let product = mul(c, vec![three.clone(), ax.clone(), ay.clone()]);
    // Both cases need a condition on the second derivatives in x and in y.
    let of_x = sub(
        c,
        &m2(
            c,
            &sub(
                c,
                &m2(c, &two, &axx),
                &m2(c, &a2(c, &powi(c, hx, 2), &m2(c, &two, &cc)), &a),
            ),
            &a,
        ),
        &m2(c, &three, &powi(c, &ax, 2)),
    );
    let of_y = sub(
        c,
        &m2(
            c,
            &a2(
                c,
                &m2(c, &two, &ayy),
                &m2(c, &sub(c, &m2(c, &two, &b), &powi(c, hy, 2)), &a),
            ),
            &a,
        ),
        &m2(c, &three, &powi(c, &ay, 2)),
    );
    let plain = sub(c, &m2(c, &mixed, &a), &product);
    let condition = add(
        c,
        vec![
            mul(c, vec![int(c, 4), powi(c, &a, 3), plain.clone()]),
            neg(c, &powi(c, &plain, 2)),
            m2(c, &of_y, &of_x),
        ],
    );
    if refute::is_not_zero(c, &plain, x, y) && refute::is_not_zero(c, &condition, x, y) {
        return Ok(None);
    }
    let dd = sub(c, &m2(c, &simplify(c, &mixed)?, &a), &product);
    if dd.is_zero() {
        let e1 = simplify(
            c,
            &a2(
                c,
                &m2(c, &three, &powi(c, &ax, 2)),
                &m2(
                    c,
                    &sub(
                        c,
                        &m2(c, &a2(c, &powi(c, hx, 2), &m2(c, &two, &cc)), &a),
                        &m2(c, &two, &axx),
                    ),
                    &a,
                ),
            ),
        )?;
        if nonzero(&e1) {
            let e2 = simplify(
                c,
                &sub(
                    c,
                    &m2(
                        c,
                        &a2(
                            c,
                            &m2(c, &two, &ayy),
                            &m2(c, &sub(c, &m2(c, &two, &b), &powi(c, hy, 2)), &a),
                        ),
                        &a,
                    ),
                    &m2(c, &three, &powi(c, &ay, 2)),
                ),
            )?;
            if e2.is_zero() {
                let e3 = simplify(
                    c,
                    &sub(
                        c,
                        &m2(
                            c,
                            &e1,
                            &sub(
                                c,
                                &m2(
                                    c,
                                    &a2(
                                        c,
                                        &m2(c, &int(c, 28), &ax),
                                        &mul(c, vec![int(c, 4), hx.clone(), a.clone()]),
                                    ),
                                    &powi(c, &a, 3),
                                ),
                                &m2(c, &e1, &a2(c, &m2(c, hy, &a), &ay)),
                            ),
                        ),
                        &mul(c, vec![diff(c, &e1, x)?, int(c, 8), powi(c, &a, 4)]),
                    ),
                )?;
                if e3.is_zero() {
                    let etaval = cancel(
                        c,
                        &div(
                            c,
                            &a2(
                                c,
                                &mul(
                                    c,
                                    vec![int(c, 4), powi(c, &a, 3), sub(c, &ax, &m2(c, hx, &a))],
                                ),
                                &m2(c, &e1, &sub(c, &m2(c, hy, &a), &ay)),
                            ),
                            &mul(c, vec![two.clone(), a.clone(), e1.clone()]),
                        ),
                    )?;
                    if !free(c, &etaval).contains(x) {
                        if let Some(i) = try_integrate(c, &etaval, y)? {
                            let etaval = exp(c, &i)?;
                            let xival = div(
                                c,
                                &mul(c, vec![int(c, -4), powi(c, &a, 3), etaval.clone()]),
                                &e1,
                            );
                            if !free(c, &xival).contains(y) {
                                return Ok(Some(vec![(xival, subs(c, &etaval, y, func)?)]));
                            }
                        }
                    }
                }
            }
        }
    } else {
        let e1 = simplify(
            c,
            &sub(
                c,
                &m2(
                    c,
                    &a2(
                        c,
                        &m2(c, &two, &ayy),
                        &m2(c, &sub(c, &m2(c, &two, &b), &powi(c, hy, 2)), &a),
                    ),
                    &a,
                ),
                &m2(c, &three, &powi(c, &ay, 2)),
            ),
        )?;
        if nonzero(&e1) {
            let e2 = simplify(
                c,
                &add(
                    c,
                    vec![
                        mul(c, vec![int(c, 4), powi(c, &a, 3), dd.clone()]),
                        neg(c, &powi(c, &dd, 2)),
                        m2(
                            c,
                            &e1,
                            &sub(
                                c,
                                &m2(
                                    c,
                                    &sub(
                                        c,
                                        &m2(c, &two, &axx),
                                        &m2(c, &a2(c, &powi(c, hx, 2), &m2(c, &two, &cc)), &a),
                                    ),
                                    &a,
                                ),
                                &m2(c, &three, &powi(c, &ax, 2)),
                            ),
                        ),
                    ],
                ),
            )?;
            if e2.is_zero() {
                let e3 = simplify(
                    c,
                    &a2(
                        c,
                        &m2(c, &neg(c, &m2(c, &a, &dd)), &diff(c, &e1, y)?),
                        &m2(
                            c,
                            &add(
                                c,
                                vec![
                                    m2(c, &sub(c, &diff(c, &e1, x)?, &m2(c, hy, &dd)), &a),
                                    mul(c, vec![three.clone(), ay.clone(), dd.clone()]),
                                    m2(c, &sub(c, &m2(c, &a, hx), &m2(c, &three, &ax)), &e1),
                                ],
                            ),
                            &e1,
                        ),
                    ),
                )?;
                if e3.is_zero() {
                    let etaval = cancel(
                        c,
                        &div(
                            c,
                            &sub(
                                c,
                                &m2(c, &sub(c, &m2(c, &a, hx), &ax), &e1),
                                &m2(c, &a2(c, &ay, &m2(c, &a, hy)), &dd),
                            ),
                            &mul(c, vec![two.clone(), a.clone(), dd.clone()]),
                        ),
                    )?;
                    if !free(c, &etaval).contains(x) {
                        if let Some(i) = try_integrate(c, &etaval, y)? {
                            let etaval = exp(c, &i)?;
                            let xival = div(c, &m2(c, &neg(c, &e1), &etaval), &dd);
                            if !free(c, &xival).contains(y) {
                                return Ok(Some(vec![(xival, subs(c, &etaval, y, func)?)]));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(None)
}

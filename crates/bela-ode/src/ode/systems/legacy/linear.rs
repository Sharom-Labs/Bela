use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_simplify::prelude::RadsimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

pub(super) fn single(f: &FuncEntry) -> Option<&Expr> {
    (f.len() == 1).then(|| &f[0])
}

/// `check_linear_2eq_order1(eq, func, func_coef)`.
pub(super) fn check_linear_2eq_order1(
    c: &Context,
    eq: &[Expr],
    func: &[FuncEntry],
    m: &FuncCoeff,
) -> Result<Option<String>> {
    // The source reads .func on each function entry. A grouped entry is a
    // list, not an applied function; report its AttributeError rather than
    // indexing a shortened function vector (and panicking across the ABI).
    let xt = func
        .first()
        .and_then(single)
        .ok_or_else(|| Error::Attribute("'list' object has no attribute 'func'".into()))?;
    let yt = func
        .get(1)
        .and_then(single)
        .ok_or_else(|| Error::Attribute("'list' object has no attribute 'func'".into()))?;
    let t = first_t(c, &eq[0])?;
    let a1 = fc(m, 0, xt, 1)?;
    let a2_ = fc(m, 1, yt, 1)?;
    let mut b1 = div(c, &neg(c, &fc(m, 0, xt, 0)?), &a1);
    let mut b2 = div(c, &neg(c, &fc(m, 1, xt, 0)?), &a2_);
    let mut c1 = div(c, &neg(c, &fc(m, 0, yt, 0)?), &a1);
    let mut c2 = div(c, &neg(c, &fc(m, 1, yt, 0)?), &a2_);
    let mut forcing = [c.zero(), c.zero()];
    for i in 0..2 {
        for j in add_args(c, &eq[i]) {
            if !has(&j, xt) && !has(&j, yt) {
                forcing[i] = a2(c, &forcing[i], &j);
            }
        }
    }
    if has(&forcing[0], &t) || has(&forcing[1], &t) {
        return Ok(None);
    }
    let (d1, d2) = (forcing[0].clone(), forcing[1].clone());
    let mut p = 0;
    let p1 = cancel(
        c,
        &div(c, &b2, &numer_denom(c, &cancel(c, &div(c, &b2, &c2))?).0),
    )?;
    let p2 = cancel(
        c,
        &div(c, &b1, &numer_denom(c, &cancel(c, &div(c, &b1, &c1))?).0),
    )?;
    let mut q = c.zero();
    for (nn, i) in [p1, p2].iter().enumerate() {
        for j in mul_args(c, &c.collect_const(i, &[], true)?) {
            if !has(&j, &t) {
                q = j.clone();
            }
            if !q.is_zero() && nn == 0 {
                let lhs_ = div(
                    c,
                    &sub(c, &div(c, &b2, &j), &b1),
                    &sub(c, &c1, &div(c, &c2, &j)),
                );
                if lhs_ == j {
                    p = 1;
                }
            } else if !q.is_zero() && nn == 1 {
                let lhs_ = div(
                    c,
                    &sub(c, &div(c, &b1, &j), &b2),
                    &sub(c, &c2, &div(c, &c1, &j)),
                );
                if lhs_ == j {
                    p = 2;
                }
            }
        }
    }
    if !d1.is_zero() || !d2.is_zero() {
        return Ok(None);
    }
    if ![&a1, &a2_, &b1, &b2, &c1, &c2].iter().any(|e| has(e, &t)) {
        return Ok(None);
    }
    b1 = div(c, &b1, &a1);
    b2 = div(c, &b2, &a2_);
    c1 = div(c, &c1, &a1);
    c2 = div(c, &c2, &a2_);
    let _ = (b1, b2, c1, c2);
    Ok(Some(if p != 0 {
        "type6".into()
    } else {
        "type7".into()
    }))
}

/// `sysode_linear_2eq_order1(match_)`.
pub(super) fn sysode_linear_2eq_order1(c: &Context, mt: &mut SysMatch) -> Result<Vec<Expr>> {
    let xt = mt.func[0][0].clone();
    let yt = mt.func[1][0].clone();
    let x = head(&xt).unwrap();
    let y = head(&yt).unwrap();
    let t = first_t(c, &mt.eq[0])?;
    for i in 0..2 {
        let co = fc(&mt.func_coeff, i, &mt.func[i][0], 1)?;
        mt.eq[i] = add(
            c,
            add_args(c, &mt.eq[i])
                .iter()
                .map(|e| div(c, e, &co))
                .collect(),
        );
    }
    let m = &mt.func_coeff;
    let ra = div(c, &neg(c, &fc(m, 0, &xt, 0)?), &fc(m, 0, &xt, 1)?);
    let rc = div(c, &neg(c, &fc(m, 1, &xt, 0)?), &fc(m, 1, &yt, 1)?);
    let rb = div(c, &neg(c, &fc(m, 0, &yt, 0)?), &fc(m, 0, &xt, 1)?);
    let rd = div(c, &neg(c, &fc(m, 1, &yt, 0)?), &fc(m, 1, &yt, 1)?);
    let mut forcing = [c.zero(), c.zero()];
    for (forcing_i, eq_i) in forcing.iter_mut().zip(&mt.eq[..2]) {
        for j in add_args(c, eq_i) {
            if !has(&j, &xt) && !has(&j, &yt) {
                *forcing_i = a2(c, forcing_i, &j);
            }
        }
    }
    if has(&forcing[0], &t) || has(&forcing[1], &t) {
        return not_impl("Only homogeneous problems are supported (and constant inhomogeneity)");
    }
    match mt.type_of_equation.as_deref() {
        Some("type6") => linear_2eq_type6(c, &x, &y, &t, &ra, &rb, &rc, &rd, &mt.eq),
        Some("type7") => linear_2eq_type7(c, &x, &y, &t, &ra, &rb, &rc, &rd, &mt.eq),
        _ => Err(Error::Type("cannot access local variable 'sol'".into())),
    }
}

#[allow(clippy::too_many_arguments)]
fn linear_2eq_type6(
    c: &Context,
    x: &FunctionHead,
    y: &FunctionHead,
    t: &Expr,
    ra: &Expr,
    rb: &Expr,
    rc: &Expr,
    rd: &Expr,
    eq_: &[Expr],
) -> Result<Vec<Expr>> {
    let cs = constants(c, eq_, 4);
    let c1 = &cs[0];
    let mut p = 0;
    let mut s = c.zero();
    let p1 = cancel(
        c,
        &div(c, rc, &numer_denom(c, &cancel(c, &div(c, rc, rd))?).0),
    )?;
    let p2 = cancel(
        c,
        &div(c, ra, &numer_denom(c, &cancel(c, &div(c, ra, rb))?).0),
    )?;
    let mut q = c.zero();
    'outer: for (n, i) in [p1, p2].iter().enumerate() {
        for j in mul_args(c, &c.collect_const(i, &[], true)?) {
            if !has(&j, t) {
                q = j.clone();
            }
            if !q.is_zero()
                && n == 0
                && div(
                    c,
                    &sub(c, &div(c, rc, &j), ra),
                    &sub(c, rb, &div(c, rd, &j)),
                ) == j
            {
                p = 1;
                s = j;
                break 'outer;
            }
            if !q.is_zero()
                && n == 1
                && div(
                    c,
                    &sub(c, &div(c, ra, &j), rc),
                    &sub(c, rd, &div(c, rb, &j)),
                ) == j
            {
                p = 2;
                s = j;
                break 'outer;
            }
        }
    }
    let xt = apply(c, x, std::slice::from_ref(t))?;
    let yt = apply(c, y, std::slice::from_ref(t))?;
    let (sol1, sol2);
    if p == 1 {
        let ex = m2(
            c,
            c1,
            &exp(
                c,
                &m2(
                    c,
                    &neg(c, &s),
                    &integral(c, &sub(c, rb, &div(c, rd, &s)), t)?,
                ),
            )?,
        );
        let equ = add(
            c,
            vec![
                diff(c, &xt, t)?,
                neg(c, &m2(c, ra, &xt)),
                neg(c, &m2(c, rb, &a2(c, &m2(c, &s, &xt), &ex))),
            ],
        );
        let hint1 = super::super::super::dsolve::classify_ode(
            c,
            &equ,
            None,
            true,
            &OdeOpts::default(),
            false,
        )?
        .ordered
        .unwrap_or_default();
        let h = hint1
            .get(1)
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        sol1 = dsolve_rhs(c, &equ, &format!("{h}_Integral"))?;
        sol2 = a2(c, &m2(c, &s, &sol1), &ex);
    } else if p == 2 {
        let ex = m2(
            c,
            c1,
            &exp(
                c,
                &m2(
                    c,
                    &neg(c, &s),
                    &integral(c, &sub(c, rd, &div(c, rb, &s)), t)?,
                ),
            )?,
        );
        let equ = add(
            c,
            vec![
                diff(c, &yt, t)?,
                neg(c, &m2(c, rc, &yt)),
                neg(c, &mul(c, vec![rd.clone(), s.clone(), yt.clone()])),
                ex.clone(),
            ],
        );
        let hint1 = super::super::super::dsolve::classify_ode(
            c,
            &equ,
            None,
            true,
            &OdeOpts::default(),
            false,
        )?
        .ordered
        .unwrap_or_default();
        let h = hint1
            .get(1)
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        sol2 = dsolve_rhs(c, &equ, &format!("{h}_Integral"))?;
        sol1 = a2(c, &m2(c, &s, &sol2), &ex);
    } else {
        return Err(Error::Type("cannot access local variable 'sol1'".into()));
    }
    Ok(vec![eq(c, &xt, &sol1)?, eq(c, &yt, &sol2)?])
}

#[allow(clippy::too_many_arguments)]
fn linear_2eq_type7(
    c: &Context,
    x: &FunctionHead,
    y: &FunctionHead,
    t: &Expr,
    ra: &Expr,
    rb: &Expr,
    rc: &Expr,
    rd: &Expr,
    eq_: &[Expr],
) -> Result<Vec<Expr>> {
    let cs = constants(c, eq_, 4);
    let (c1, c2) = (&cs[0], &cs[1]);
    let d = |e: &Expr| diff(c, e, t);
    let xt = apply(c, x, std::slice::from_ref(t))?;
    let yt = apply(c, y, std::slice::from_ref(t))?;
    // For u' = a*u + b*v, eliminate v and reconstruct it from that
    // very equation. Solving another first-order problem for v would
    // introduce an independent third constant and need not solve the system.
    for (u, v, a, b, cc, dd) in [(&xt, &yt, ra, rb, rc, rd), (&yt, &xt, rd, rc, rb, ra)] {
        if b.is_zero() {
            continue;
        }
        let log_derivative = div(c, &d(b)?, b);
        let shift = a2(c, &log_derivative, dd);
        let first = cancel(c, &a2(c, a, &shift))?;
        let zeroth = cancel(c, &sub(c, &a2(c, &m2(c, b, cc), &d(a)?), &m2(c, a, &shift)))?;
        if !(zeroth.is_zero() || !has(&first, t) && !has(&zeroth, t)) {
            continue;
        }
        let scalar = sub(
            c,
            &diffn(c, u, t, 2)?,
            &a2(c, &m2(c, &first, &d(u)?), &m2(c, &zeroth, u)),
        );
        let body = dsolve_rhs(c, &scalar, "default")?;
        let other = cancel(c, &div(c, &sub(c, &d(&body)?, &m2(c, a, &body)), b))?;
        let residual = sub(
            c,
            &d(&other)?,
            &a2(c, &m2(c, cc, &body), &m2(c, dd, &other)),
        );
        if cancel(c, &residual)?.is_zero() {
            let u_sol = eq(c, u, &body)?;
            let v_sol = eq(c, v, &other)?;
            return Ok(if u == &xt {
                vec![u_sol, v_sol]
            } else {
                vec![v_sol, u_sol]
            });
        }
    }
    let (sol1, sol2) = {
        let x0 = apply(
            c,
            &FunctionHead::undefined("x0", &[])?,
            std::slice::from_ref(t),
        )?;
        let y0 = apply(
            c,
            &FunctionHead::undefined("y0", &[])?,
            std::slice::from_ref(t),
        )?;
        let ff = exp(c, &integral(c, ra, t)?)?;
        let pp = exp(c, &integral(c, rd, t)?)?;
        let int_ = integral(
            c,
            &div(
                c,
                &mul(c, vec![rb.clone(), ff.clone(), pp.clone()]),
                &powi(c, &x0, 2),
            ),
            t,
        )?;
        let sol1 = a2(
            c,
            &m2(c, c1, &x0),
            &mul(c, vec![c2.clone(), x0.clone(), int_.clone()]),
        );
        let sol2 = a2(
            c,
            &m2(c, c1, &y0),
            &m2(
                c,
                c2,
                &a2(c, &div(c, &m2(c, &ff, &pp), &x0), &m2(c, &y0, &int_)),
            ),
        );
        (sol1, sol2)
    };
    Ok(vec![eq(c, &xt, &sol1)?, eq(c, &yt, &sol2)?])
}

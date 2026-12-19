//! The homogeneous-coefficient solvers (`1st_homogeneous_coeff_*`),
//! `linear_coefficients`, `separable_reduced` and `homogeneous_order`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Matched;
use super::first_order::wilds;
use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::ode::hints::Hint;
use crate::ode::problem::OdeProblem;
use crate::ode::simp::{ode_sol_simplicity, odesimp};
use crate::ode::util::*;

/// `homogeneous_order(eq, *symbols)`: the order of homogeneity of `eq` in
/// `symbols`, or `None` when it isn't homogeneous.
pub fn homogeneous_order(c: &Context, eq: &Expr, symbols: &[Expr]) -> Result<Option<Expr>> {
    if symbols.is_empty() {
        return value_err("homogeneous_order: no symbols were given.");
    }
    let mut symset: Vec<Expr> = vec![];
    for s in symbols {
        if !symset.contains(s) {
            symset.push(s.clone());
        }
    }
    if has_order(eq) || has_where(eq, is_derivative) {
        return Ok(None);
    }
    if is_number(eq) || crate::assume::is_number(eq) {
        return Ok(Some(c.zero()));
    }
    let mut eq = eq.clone();
    let funcs: Vec<Expr> = symset.iter().filter(|j| is_function(j)).cloned().collect();
    for (counter, i) in funcs.into_iter().enumerate() {
        if i.args().iter().any(|a| !symset.contains(a)) {
            return Ok(None);
        }
        let d = c.dummy(Some(&format!("d{counter}")), &[], None)?;
        eq = subs(c, &eq, &i, &d)?;
        symset.retain(|s| *s != i);
        symset.push(d);
    }
    let fs = free(c, &eq);
    if !symset.iter().any(|s| fs.contains(s)) {
        return Ok(None);
    }
    if is_function(&eq) {
        let inner = homogeneous_order(c, &eq.args()[0], &symset)?;
        return Ok(if inner.is_some_and(|o| o.is_zero()) {
            Some(c.zero())
        } else {
            None
        });
    }
    let t = c.dummy(Some("t"), &[(crate::assume::Fact::Positive, true)], None)?;
    let reps: Vec<(Expr, Expr)> = symset.iter().map(|i| (i.clone(), m2(c, &t, i))).collect();
    let scaled = subs_seq(c, &eq, &reps)?;
    let parts = separatevars_dict(c, &scaled, std::slice::from_ref(&t))?
        .expect("one symbol always separates");
    let eqs = &parts[0];
    if eqs.is_one() {
        return Ok(Some(c.zero()));
    }
    let (_, d) = as_independent(c, eqs, std::slice::from_ref(&t), Some(false));
    let (b, e) = base_exp(c, &d);
    Ok((b == t).then_some(e))
}

/// `_verify` of `1st_homogeneous_coeff_subs_dep_div_indep` (`dep`) or
/// `..._indep_div_dep`: the separated coefficients if both are
/// homogeneous of the same order.
fn homogeneous_check(
    p: &OdeProblem,
    vals: &[Expr],
    dep: bool,
) -> Result<Option<(Expr, Expr, Expr, Expr)>> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let y = dummy(c, "y");
    let d = separatevars(c, &subs(c, &vals[0], fx, &y)?)?;
    let e = separatevars(c, &subs(c, &vals[1], fx, &y)?)?;
    let syms = [x.clone(), y.clone()];
    let ordera = homogeneous_order(c, &d, &syms)?;
    let orderb = homogeneous_order(c, &e, &syms)?;
    if ordera.is_some() && ordera == orderb {
        let u = dummy(c, "u");
        let t = if dep {
            subs_dict(
                c,
                &a2(c, &d, &m2(c, &u, &e)),
                &[(x.clone(), c.one()), (y.clone(), u.clone())],
            )?
        } else {
            subs_dict(
                c,
                &a2(c, &e, &m2(c, &u, &d)),
                &[(x.clone(), u.clone()), (y.clone(), c.one())],
            )?
        };
        if !simplify(c, &t)?.is_zero() {
            return Ok(Some((d, e, y, u)));
        }
    }
    Ok(None)
}

pub(super) fn homogeneous_verify(
    p: &OdeProblem,
    hint: Hint,
    vals: Vec<Expr>,
) -> Result<Option<Matched>> {
    let c = &p.c;
    let found = match hint {
        Hint::HomogeneousCoeffSubsDepDivIndep => homogeneous_check(p, &vals, true)?,
        Hint::HomogeneousCoeffSubsIndepDivDep => homogeneous_check(p, &vals, false)?,
        _ => {
            if homogeneous_check(p, &vals, false)?.is_none() {
                return Ok(None);
            }
            homogeneous_check(p, &vals, true)?
        }
    };
    Ok(found.map(|(d, e, y, u)| Matched::Homogeneous {
        d,
        e,
        y,
        u,
        xarg: c.zero(),
        yarg: c.zero(),
    }))
}

/// `LinearCoefficients._linear_coeff_match`: the shift `(xarg, yarg)`
/// making the coefficients homogeneous.
pub fn linear_coeff_match(c: &Context, expr: &Expr, func: &Expr) -> Result<Option<(Expr, Expr)>> {
    let x = &func.args()[0];
    let f = head(func).unwrap();
    let abc = |eq: &Expr| -> Option<(Expr, Expr, Expr)> {
        let eq = mexpand(c, eq);
        let cc = as_independent(c, &eq, &[x.clone(), func.clone()], Some(true)).0;
        if !is_rational_lit(&cc) {
            return None;
        }
        let a = coeff(c, &eq, x);
        if !is_rational_lit(&a) {
            return None;
        }
        let b = coeff(c, &eq, func);
        if !is_rational_lit(&b) {
            return None;
        }
        let rebuilt = add(c, vec![m2(c, &a, x), m2(c, &b, func), cc.clone()]);
        (eq == rebuilt).then_some((a, b, cc))
    };
    type M7 = (Expr, Expr, Expr, Expr, Expr, Expr, Expr);
    let matchf = |arg: &Expr| -> Result<Option<M7>> {
        let (n, d) = numer_denom(c, &together(c, arg)?);
        let Some((a1, b1, c1)) = abc(&n) else {
            return Ok(None);
        };
        let Some((a2_, b2, c2)) = abc(&d) else {
            return Ok(None);
        };
        let dd = sub(c, &m2(c, &a2_, &b1), &m2(c, &a1, &b2));
        if (!c1.is_zero() || !c2.is_zero()) && !dd.is_zero() {
            return Ok(Some((a1, b1, c1, a2_, b2, c2, dd)));
        }
        Ok(None)
    };
    let mut m: Vec<Expr> = atoms_where(expr, is_function)
        .into_iter()
        .filter(|fi| {
            head(fi).is_none_or(|h| h.id() != f.id())
                && fi.args().len() == 1
                && !is_function(&fi.args()[0])
        })
        .map(|fi| fi.args()[0].clone())
        .collect();
    if m.is_empty() {
        m.push(expr.clone());
    }
    let m1 = matchf(&m.pop().unwrap())?;
    let Some(m1) = m1 else { return Ok(None) };
    for mi in &m {
        if matchf(mi)?.as_ref() != Some(&m1) {
            return Ok(None);
        }
    }
    let (a1, b1, c1, a2_, b2, c2, denom) = m1;
    Ok(Some((
        div(c, &sub(c, &m2(c, &b2, &c1), &m2(c, &b1, &c2)), &denom),
        div(c, &sub(c, &m2(c, &a1, &c2), &m2(c, &a2_, &c1)), &denom),
    )))
}

pub(super) fn linear_coefficients_verify(
    p: &OdeProblem,
    vals: Vec<Expr>,
) -> Result<Option<Matched>> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let w = wilds(p, Hint::LinearCoefficients)?;
    let (a, b) = (&w[0], &w[1]);
    let ff = div(c, &vals[0], &vals[1]);
    let Some((xarg, yarg)) = linear_coeff_match(c, &ff, fx)? else {
        return Ok(None);
    };
    let u = dummy(c, "u");
    let t = dummy(c, "t");
    let y = dummy(c, "y");
    let df = p.df(1)?;
    let dummy_eq = subs_seq(
        c,
        &p.eq,
        &[(df.clone(), t.clone()), (fx.clone(), u.clone())],
    )?;
    let reps = [
        (x.clone(), a2(c, x, &xarg)),
        (u.clone(), a2(c, &u, &yarg)),
        (t.clone(), df.clone()),
        (u.clone(), fx.clone()),
    ];
    let dummy_eq = simplify(c, &subs_seq(c, &dummy_eq, &reps)?)?;
    let collected = collect(c, &expand(c, &dummy_eq)?, &[df.clone(), fx.clone()], None)?;
    let Some(r2) = mtch(c, &collected, &a2(c, &m2(c, a, &df), b))? else {
        return Ok(None);
    };
    let d = get0(c, &r2, b);
    let e = get0(c, &r2, a);
    let syms = [x.clone(), fx.clone()];
    let orderd = homogeneous_order(c, &d, &syms)?;
    let ordere = homogeneous_order(c, &e, &syms)?;
    if orderd.is_some() && orderd == ordere {
        return Ok(Some(Matched::Homogeneous {
            d: subs(c, &d, fx, &y)?,
            e: subs(c, &e, fx, &y)?,
            y,
            u: dummy(c, "u"),
            xarg,
            yarg,
        }));
    }
    Ok(None)
}

/// `SeparableReduced._degree`.
fn degree_of(c: &Context, exprs: &[Expr], x: &Expr) -> Expr {
    for val in exprs {
        if has(val, x) {
            if let Node::Pow([b, e]) = val.node() {
                if b == x {
                    return e.clone();
                }
            }
            if val == x {
                return c.one();
            }
            return degree_of(c, &args(val), x);
        }
    }
    c.zero()
}

/// `SeparableReduced._powers`.
fn powers(c: &Context, expr: &Expr, x: &Expr, fx: &Expr, y: &Expr) -> Result<Vec<Expr>> {
    let exprs = match expr.node() {
        Node::Add(_) => atoms_where(expr, is_add),
        Node::Mul(_) => atoms_where(expr, is_mul),
        Node::Pow(_) => atoms_where(expr, is_pow),
        _ => vec![expr.clone()],
    };
    let mut pows: Vec<Expr> = vec![];
    for arg in exprs {
        if has(&arg, x) {
            let (_, u) = as_independent(c, &arg, &[x.clone(), fx.clone()], None);
            let us = subs(c, &u, fx, y)?;
            let pw = div(
                c,
                &degree_of(c, std::slice::from_ref(&us), x),
                &degree_of(c, std::slice::from_ref(&us), y),
            );
            if !pows.contains(&pw) {
                pows.push(pw);
            }
        }
    }
    Ok(pows)
}

pub(super) fn separable_reduced_verify(p: &OdeProblem, vals: Vec<Expr>) -> Result<Option<Matched>> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let factor = simplify(
        c,
        &mul(
            c,
            vec![
                x.clone(),
                powi(c, fx, -1),
                vals[0].clone(),
                powi(c, &vals[1], -1),
            ],
        ),
    )?;
    let (num, dem) = numer_denom(c, &factor);
    let num = expand(c, &num)?;
    let dem = expand(c, &dem)?;
    // `_powers` makes a new Dummy `y` each call; the last one is used.
    let y0 = dummy(c, "y");
    let mut pows = powers(c, &num, x, fx, &y0)?;
    let y = dummy(c, "y");
    for pw in powers(c, &dem, x, fx, &y)? {
        if !pows.contains(&pw) {
            pows.push(pw);
        }
    }
    if pows.len() == 1 && !is_special(&pows[0], crate::expr::Special::ComplexInfinity) {
        let t = dummy(c, "t");
        let key = m2(c, &pow(c, x, &pows[0]), fx);
        let num = subs(c, &num, &key, &t)?;
        let dem = subs(c, &dem, &key, &t)?;
        let test = div(c, &num, &dem);
        let fs = free(c, &test);
        if fs.len() == 1 && fs.contains(&t) {
            let u = subs(c, &test, &t, &y)?;
            let power = pows[0].clone();
            let ycoeff = powi(c, &m2(c, &y, &sub(c, &power, &u)), -1);
            return Ok(Some(Matched::Separable {
                m1: [neg(c, &powi(c, x, -1)), c.one(), c.one()],
                m2: [c.one(), ycoeff, c.one()],
                y,
                fx: m2(c, &pow(c, x, &power), fx),
            }));
        }
    }
    Ok(None)
}

/// `_get_general_solution` of `..._subs_indep_div_dep` (`indep`) or
/// `..._subs_dep_div_indep`.
fn subs_solution(p: &OdeProblem, m: &Matched, indep: bool) -> Result<Expr> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let Matched::Homogeneous {
        d,
        e,
        y,
        u,
        xarg,
        yarg,
    } = m
    else {
        unreachable!()
    };
    let u1 = dummy(c, "u1");
    let c1 = p.numbered_constants(1).pop().unwrap();
    let sol = if indep {
        let f = subs_dict(
            c,
            &div(c, &neg(c, d), &a2(c, e, &m2(c, &u1, d))),
            &[(x.clone(), u1.clone()), (y.clone(), c.one())],
        )?;
        let int = integral_lim(c, &simplify(c, &f)?, &u1, None, Some(&div(c, x, fx)))?;
        let s = eq(c, &log(c, fx)?, &a2(c, &int, &log(c, &c1)?))?;
        c.logcombine(&s, true)
    } else {
        let f = subs_dict(
            c,
            &div(c, &neg(c, e), &a2(c, d, &m2(c, &u1, e))),
            &[(x.clone(), c.one()), (y.clone(), u1.clone())],
        )?;
        let int = integral_lim(c, &f, &u1, None, Some(&div(c, fx, x)))?;
        let s = eq(c, &log(c, x)?, &a2(c, &int, &log(c, &c1)?))?;
        c.logcombine(&s, true)
    };
    let s = subs(c, &sol, fx, u)?;
    subs_seq(
        c,
        &s,
        &[
            (u.clone(), sub(c, u, yarg)),
            (x.clone(), sub(c, x, xarg)),
            (u.clone(), fx.clone()),
        ],
    )
}

pub(super) fn solution(
    p: &OdeProblem,
    hint: Hint,
    m: &Matched,
    simplify_flag: bool,
) -> Result<Vec<Expr>> {
    match hint {
        Hint::HomogeneousCoeffSubsIndepDivDep => Ok(vec![subs_solution(p, m, true)?]),
        Hint::HomogeneousCoeffSubsDepDivIndep => Ok(vec![subs_solution(p, m, false)?]),
        _ => {
            // HomogeneousCoeffBest._get_general_solution
            let fx = &p.func;
            let mut sol1 = vec![subs_solution(p, m, true)?];
            let mut sol2 = vec![subs_solution(p, m, false)?];
            if simplify_flag {
                sol1 = odesimp(
                    &p.c,
                    &p.eq,
                    &sol1[0],
                    fx,
                    "1st_homogeneous_coeff_subs_indep_div_dep",
                )?;
                sol2 = odesimp(
                    &p.c,
                    &p.eq,
                    &sol2[0],
                    fx,
                    "1st_homogeneous_coeff_subs_dep_div_indep",
                )?;
            }
            let s1 = ode_sol_simplicity(&p.c, &sol1, fx, false)?;
            let s2 = ode_sol_simplicity(&p.c, &sol2, fx, false)?;
            Ok(if s2 < s1 { sol2 } else { sol1 })
        }
    }
}

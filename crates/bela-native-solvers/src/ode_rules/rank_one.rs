//! Bounded native reductions for small coupled systems.
use bela_core::{Context, Expr, Result};
use bela_ode::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
use bela_ode::ode::util::*;

/// Eliminate a dependent variable using the algebraic constraint obtained
/// from two equations with proportional derivative rows.
pub(super) fn rank_one_descriptor(
    c: &Context,
    equations: &[Expr],
    funcs: &[Expr],
) -> Result<Option<Vec<Expr>>> {
    let ([first, second], [u, v]) = (equations, funcs) else {
        return Ok(None);
    };
    if u == v
        || !is_applied_undef(u)
        || !is_applied_undef(v)
        || u.args().len() != 1
        || u.args() != v.args()
        || !is_symbol(&u.args()[0])
    {
        return Ok(None);
    }
    let t = &u.args()[0];
    let du = diff(c, u, t)?;
    let dv = diff(c, v, t)?;
    let residual = |e: &Expr| -> Result<Expr> {
        expand(
            c,
            &if is_eq(e) {
                sub(c, &lhs(e), &rhs(e))
            } else {
                e.clone()
            },
        )
    };
    let a = residual(first)?;
    let b = residual(second)?;
    let derivatives = [(du.clone(), c.zero()), (dv.clone(), c.zero())];
    let a0 = xreplace(&a, &derivatives)?;
    let b0 = xreplace(&b, &derivatives)?;
    if has_where(&a0, is_derivative) || has_where(&b0, is_derivative) {
        return Ok(None);
    }
    let [ad, av] = [&du, &dv].map(|d| coeff(c, &a, d));
    let [bd, bv] = [&du, &dv].map(|d| coeff(c, &b, d));
    if ![&ad, &av, &bd, &bv].into_iter().all(is_rational_lit) {
        return Ok(None);
    }
    let lin = |x: &Expr, y: &Expr| a2(c, &m2(c, x, &du), &m2(c, y, &dv));
    if !cancel(c, &sub(c, &a, &a2(c, &a0, &lin(&ad, &av))))?.is_zero()
        || !cancel(c, &sub(c, &b, &a2(c, &b0, &lin(&bd, &bv))))?.is_zero()
    {
        return Ok(None);
    }
    let scale = if !ad.is_zero() {
        div(c, &bd, &ad)
    } else if !av.is_zero() {
        div(c, &bv, &av)
    } else {
        return Ok(None);
    };
    if !sub(c, &bd, &m2(c, &scale, &ad)).is_zero() || !sub(c, &bv, &m2(c, &scale, &av)).is_zero() {
        return Ok(None);
    }
    let constraint = expand(c, &sub(c, &b0, &m2(c, &scale, &a0)))?;
    let solve_coeff = coeff(c, &constraint, u);
    if solve_coeff.is_zero() || !is_rational_lit(&solve_coeff) {
        return Ok(None);
    }
    let rem = xreplace(&constraint, &[(u.clone(), c.zero())])?;
    if !cancel(
        c,
        &sub(c, &constraint, &a2(c, &rem, &m2(c, &solve_coeff, u))),
    )?
    .is_zero()
    {
        return Ok(None);
    }
    let reconstructed = div(c, &neg(c, &rem), &solve_coeff);
    let scalar = expand(
        c,
        &xreplace(
            &a,
            &[
                (u.clone(), reconstructed.clone()),
                (du.clone(), diff(c, &reconstructed, t)?),
            ],
        )?,
    )?;
    if bela_ode::ode::deutils::ode_order(&scalar, v) != 1 {
        return Ok(None);
    }
    // A descriptor elimination can produce a nonlinear scalar equation.
    // This rule only promises a bounded linear reduction with constant pivots.
    let Some(linear) = bela_ode::ode::problem::linear_coefficients(c, &scalar, v, 1)? else {
        return Ok(None);
    };
    if !linear.terms.iter().all(is_rational_lit) || linear.terms[1].is_zero() {
        return Ok(None);
    }
    let DsolveOut::Sols(solutions) = dsolve(c, &scalar, Some(v), true, &OdeOpts::default())? else {
        return Ok(None);
    };
    let [sol] = solutions.as_slice() else {
        return Ok(None);
    };
    if !is_eq(sol) || lhs(sol) != *v || has(&rhs(sol), v) {
        return Ok(None);
    }
    let vy = rhs(sol);
    let uy = xreplace(&reconstructed, &[(v.clone(), vy.clone())])?;
    let jets = [
        (u.clone(), uy.clone()),
        (v.clone(), vy.clone()),
        (du, diff(c, &uy, t)?),
        (dv, diff(c, &vy, t)?),
    ];
    for original in [&a, &b] {
        if !cancel(c, &expand(c, &xreplace(original, &jets)?)?)?.is_zero() {
            return Ok(None);
        }
    }
    Ok(Some(vec![eq(c, u, &uy)?, eq(c, v, &vy)?]))
}

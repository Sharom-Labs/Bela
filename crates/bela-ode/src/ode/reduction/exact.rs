//! Equations that are the derivative of one of the first order.
#[allow(unused_imports)]
use crate::prelude::*;

#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Jet, is_zero, satisfies, vanishes};
use crate::Result;
use crate::expr::{Context, Expr};
use crate::ode::util::*;

/// `F(x, y, y')` with `dF/dx` equal to the equation.
pub(super) fn integral(c: &Context, j: &Jet) -> Result<Option<Expr>> {
    let by = expand(c, &diff(c, &j.e, &j.q)?)?;
    if has(&by, &j.q) {
        return Ok(None);
    }
    let rest = subs(c, &j.e, &j.q, &c.zero())?;
    let polynomial = |e: &Expr, s: &Expr| c.poly_new(e, std::slice::from_ref(s), None).is_ok();
    // The integrals here are only of polynomials in the variable, and of what
    // doesn't have it.
    let primitive = |e: &Expr, s: &Expr| -> Result<Option<Expr>> {
        if !has(e, s) {
            return Ok(Some(m2(c, e, s)));
        }
        let known = polynomial(e, s);
        let _ = crate::build::take_pending_error();
        if !known {
            return Ok(super::attempt(200_000, || integrate(c, e, s))?
                .filter(|e| !has_integral(e) && !has_infinity(e)));
        }
        Ok(Some(integrate(c, e, s)?))
    };
    let along = |e: &Expr| -> Result<Expr> {
        Ok(a2(c, &diff(c, e, &j.x)?, &m2(c, &j.p, &diff(c, e, &j.y)?)))
    };
    let Some(first) = primitive(&by, &j.p)? else {
        return Ok(None);
    };
    // What is left has to be G_x + p*G_y.
    let left = expand(c, &sub(c, &rest, &along(&first)?))?;
    let slope = expand(c, &diff(c, &left, &j.p)?)?;
    if has(&slope, &j.p) {
        return Ok(None);
    }
    let Some(second) = primitive(&slope, &j.y)? else {
        return Ok(None);
    };
    let last = expand(c, &sub(c, &left, &along(&second)?))?;
    if has(&last, &j.p) || has(&last, &j.y) {
        return Ok(None);
    }
    let Some(third) = primitive(&last, &j.x)? else {
        return Ok(None);
    };
    let whole = add(c, vec![first, second, third]);
    let check = sub(
        c,
        &a2(c, &along(&whole)?, &m2(c, &j.q, &diff(c, &whole, &j.p)?)),
        &j.e,
    );
    Ok((is_zero(c, &check) || vanishes(c, &check, &j.x)).then_some(whole))
}

pub(super) fn solve(c: &Context, j: &Jet, func: &Expr, k: &[Expr]) -> Result<Vec<Expr>> {
    let Some(whole) = integral(c, j)? else {
        return Ok(vec![]);
    };
    let slope = diff(c, func, &j.x)?;
    let pairs = [(j.y.clone(), func.clone()), (j.p.clone(), slope)];
    // A parameter while the equation of the first order is solved.
    let level = dummy(c, "C");
    let equation = sub(c, &xreplace(&whole, &pairs)?, &level);
    let known = free(c, &equation);
    let solve = || crate::ode::dsolve::dsolve_default(c, &equation, func);
    let Some(found) = super::attempt(super::FIRST_ORDER, solve)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for s in found {
        if has_order(&s) || !is_eq(&s) {
            continue;
        }
        let new: Vec<Expr> = free(c, &s)
            .into_iter()
            .filter(|s| !known.contains(s))
            .collect();
        let [constant] = new.as_slice() else { continue };
        let pairs = [
            (level.clone(), k[0].clone()),
            (constant.clone(), k[1].clone()),
        ];
        let s = xreplace(&s, &pairs)?;
        if satisfies(c, j, func, &s)? {
            out.push(s);
        }
    }
    Ok(out)
}

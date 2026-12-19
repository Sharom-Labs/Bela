//! Causal Green function for real constant-coefficient second-order IVPs.

use super::deutils::{ode_order, preprocess};
use super::dsolve::OdeOpts;
use super::initial_data::second_order_initial_data;
use super::problem::linear_coefficients;
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr, Func};

#[doc(hidden)]
pub fn solve(
    c: &Context,
    equation: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    solve_impl(c, equation, f, opts, false)
}

pub(super) fn solve_at_anchor(
    c: &Context,
    equation: &Expr,
    f: &Expr,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    solve_impl(c, equation, Some(f), opts, true)
}

fn solve_impl(
    c: &Context,
    equation: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
    require_anchor_impulse: bool,
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    if opts.hint() != "default" || opts.ics.len() != 2 || !has_func(equation, Func::DiracDelta) {
        return Ok(None);
    }
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, f)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 || !is_symbol(&f.args()[0]) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let Some((point, value, slope)) = second_order_initial_data(c, &f, x, &opts.ics)? else {
        return Ok(None);
    };
    let Some(coef) = linear_coefficients(c, &residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, leading] = coef.terms.as_slice() else {
        return Ok(None);
    };
    if !coef.terms.iter().all(is_rational_lit) || leading.is_zero() {
        return Ok(None);
    }
    let p = div(c, a1, leading);
    let q = div(c, a0, leading);
    let center = div(c, &neg(c, &p), &int(c, 2));
    let discriminant = sub(c, &powi(c, &center, 2), &q);
    let green = |u: &Expr| -> Result<Expr> {
        let part = if discriminant.is_zero() {
            u.clone()
        } else if facts(&discriminant).positive() == Some(true) {
            let root = sqrt(c, &discriminant);
            div(c, &f1(c, Func::Sinh, &m2(c, &root, u))?, &root)
        } else {
            let root = sqrt(c, &neg(c, &discriminant));
            div(c, &f1(c, Func::Sin, &m2(c, &root, u))?, &root)
        };
        Ok(m2(c, &exp(c, &m2(c, &center, u))?, &part))
    };
    let forcing = expand(c, &div(c, &neg(c, &coef.rhs), leading))?;
    let terms = add_args(c, &forcing);
    if terms.len() > 16 {
        return Ok(None);
    }
    let mut regular = Vec::new();
    let mut response = Vec::new();
    let mut anchor_impulse = false;
    for term in terms {
        let deltas = atoms_where(&term, |e| {
            has_func(e, Func::DiracDelta)
                && matches!(e.node(), crate::expr::Node::Func(Func::DiracDelta, _))
        });
        let delta = match deltas.as_slice() {
            [] => {
                regular.push(term);
                continue;
            }
            [delta] if delta.args().len() == 1 => delta,
            _ => return Ok(None),
        };
        let argument = &delta.args()[0];
        if !cancel(c, &sub(c, &diff(c, argument, x)?, &c.one()))?.is_zero() {
            return Ok(None);
        }
        let event = neg(c, &subs(c, argument, x, &c.zero())?);
        let delay = cancel(c, &sub(c, &event, &point))?;
        if has(&event, x) || (!delay.is_zero() && facts(&delay).positive() != Some(true)) {
            return Ok(None);
        }
        anchor_impulse |= delay.is_zero();
        let scale = coeff(c, &term, delta);
        if scale.is_zero()
            || has_func(&scale, Func::DiracDelta)
            || has_func(&scale, Func::Heaviside)
            || !cancel(c, &sub(c, &term, &m2(c, &scale, delta)))?.is_zero()
        {
            return Ok(None);
        }
        let weight = subs(c, &scale, x, &event)?;
        if facts(&weight).finite() != Some(true) {
            return Ok(None);
        }
        let u = sub(c, x, &event);
        response.push(mul(
            c,
            vec![weight, green(&u)?, f1(c, Func::Heaviside, &u)?],
        ));
    }
    if response.is_empty() || (require_anchor_impulse && !anchor_impulse) {
        return Ok(None);
    }
    let u = dummy(c, "green_time");
    let g = green(&u)?;
    let g0 = subs(c, &g, &u, &c.zero())?;
    let dg = diff(c, &g, &u)?;
    if !g0.is_zero() || !subs(c, &dg, &u, &c.zero())?.is_one() {
        return Ok(None);
    }
    let homogeneous = a2(
        c,
        &m2(c, &value, &a2(c, &dg, &m2(c, &p, &g))),
        &m2(c, &slope, &g),
    );
    response.push(subs(c, &homogeneous, &u, &sub(c, x, &point))?);
    if !regular.is_empty() {
        let t = dummy(c, "forcing_time");
        let regular = subs(c, &add(c, regular), x, &t)?;
        let kernel = green(&sub(c, x, &t))?;
        response.push(integral_lim(
            c,
            &m2(c, &kernel, &regular),
            &t,
            Some(&point),
            Some(x),
        )?);
    }
    Ok(Some(eq(c, &f, &add(c, response))?))
}

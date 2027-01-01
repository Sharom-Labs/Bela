//! The equations of Clairaut and d'Alembert: `f = x*phi(p) + g(p)` with
//! `p = f'`.
//!
//! For `phi(p) = p` the lines `C1*x + g(C1)` and their envelope solve it.
//! Otherwise `x` satisfies a linear equation as a function of `p`, and `p`
//! is a function of `x` and `f` from the equation itself.
#[allow(unused_imports)]
use crate::prelude::*;

use super::deutils::ode_order;
use super::problem::{constant_exclusions, numbered_symbols};
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr};
use crate::solve::SolveFlags;
use bela_core::traverse::has_where;

/// `(p, phi, g)`, if the equation has this form and is not linear in `p`, and
/// whether it is a polynomial in all.
fn parts(c: &Context, residual: &Expr, func: &Expr) -> Result<Option<([Expr; 3], bool)>> {
    let x = &func.args()[0];
    let (y, p) = (dummy(c, "y"), dummy(c, "p"));
    let plain = subs(c, residual, &diff(c, func, x)?, &p)?;
    let plain = subs(c, &plain, func, &y)?;
    if !applied_undefs(&plain).is_empty() {
        return Ok(None);
    }
    let plain = expand(c, &plain)?;
    let polynomial = super::series::is_polynomial_all(c, &plain);
    let second = expand(c, &diffn(c, &plain, &p, 2)?)?;
    let Some(terms) = c.linear_coeffs(&plain, &[y.clone(), x.clone()]) else {
        return Ok(None);
    };
    let [of_y, of_x, rest] = &terms[..] else {
        return Ok(None);
    };
    if second.is_zero() || of_y.is_zero() || of_x.is_zero() {
        return Ok(None);
    }
    // Also where `g` has a root or a logarithm, which stays as it is.
    if [of_y, of_x, rest].iter().any(|e| has(e, &y) || has(e, x)) {
        return Ok(None);
    }
    let over = |e: &Expr| neg(c, &div(c, e, of_y));
    let (slope, shift) = (cancel(c, &over(of_x))?, over(rest));
    let shift = if polynomial {
        cancel(c, &shift)?
    } else {
        shift
    };
    Ok(Some(([p, slope, shift], polynomial)))
}

pub(super) fn solve(c: &Context, residual: &Expr, func: &Expr) -> Result<Option<Vec<Expr>>> {
    if func.args().len() != 1 || ode_order(residual, func) != 1 {
        return Ok(None);
    }
    let x = &func.args()[0];
    let Some(([p, slope, shift], polynomial)) = parts(c, residual, func)? else {
        return Ok(None);
    };
    let one = std::slice::from_ref;
    let constant = &numbered_symbols(c, "C", 1, &constant_exclusions(c, one(residual)), 1)[0];
    let gap = cancel(c, &sub(c, &p, &slope))?;
    let line = |at: &Expr| -> Result<Expr> {
        let body = subs(c, &a2(c, &m2(c, x, &p), &shift), &p, at)?;
        super::util::eq(c, func, &body)
    };
    if !polynomial {
        if !gap.is_zero() {
            return Ok(None);
        }
        // `p = C1` solves the equation for every `g`.
        let mut found = vec![line(constant)?];
        found.extend(envelopes(c, residual, func, &p, &shift)?);
        return Ok(Some(found));
    }
    if gap.is_zero() {
        let mut found = vec![line(constant)?];
        // The envelope of the lines.
        let touching = numer_denom(c, &a2(c, x, &diff(c, &shift, &p)?)).0;
        if has(&touching, &p)
            && let Ok(points) = solve_list(c, &touching, &p, SolveFlags::default())
        {
            for at in points {
                let solution = line(&at)?;
                if !is_eq(&solution) {
                    // A pole of the shift, where the numerator is zero as well.
                    continue;
                }
                let left = super::subscheck::sub_func_doit(c, residual, func, &rhs(&solution));
                if matches!(left.and_then(|r| simplify(c, &r)), Ok(r) if r.is_zero()) {
                    found.push(solution);
                }
            }
        }
        return Ok(Some(found));
    }
    let slopes = solve_list(
        c,
        &numer_denom(c, &sub(c, func, &a2(c, &m2(c, x, &slope), &shift))).0,
        &p,
        SolveFlags::default(),
    )?;
    if !(1..=2).contains(&slopes.len()) {
        return Ok(None);
    }
    // dx/dp = (phi'(p)*x + g'(p))/(p - phi(p))
    let integrated = |e: &Expr| -> Result<Option<Expr>> {
        let done = integrate(c, e, &p)?;
        Ok((!has_where(&done, |e| is_kind(e, crate::expr::Compound::Integral))).then_some(done))
    };
    let Some(exponent) = integrated(&cancel(c, &div(c, &diff(c, &slope, &p)?, &gap))?)? else {
        return Ok(None);
    };
    let factor = powsimp(c, &exp(c, &neg(c, &exponent))?);
    let Some(moment) = integrated(&div(c, &m2(c, &factor, &diff(c, &shift, &p)?), &gap))? else {
        return Ok(None);
    };
    let relation = sub(c, &m2(c, &factor, x), &moment);
    let mut found = vec![];
    for at in &slopes {
        let curve = subs(c, &relation, &p, at)?;
        if has_infinity(&curve) {
            return Ok(None);
        }
        found.push(super::util::eq(c, &curve, constant)?);
    }
    // The lines with a slope that phi keeps.
    if has(&gap, &p) {
        for at in solve_for(c, &numer_denom(c, &gap).0, &p, SolveFlags::default())? {
            let body = subs(c, &a2(c, &m2(c, x, &slope), &shift), &p, &at)?;
            if !has_infinity(&body) {
                found.push(super::util::eq(c, func, &body)?);
            }
        }
    }
    Ok(Some(found))
}

/// The envelopes of the lines `x*p + shift`, where the slope is found from
/// `x + shift'(p) = 0` within a limit. A root in the shift can belong to the
/// other branch, so each is put into the equation.
fn envelopes(
    c: &Context,
    residual: &Expr,
    func: &Expr,
    p: &Expr,
    shift: &Expr,
) -> Result<Vec<Expr>> {
    /// Longer ones are of no use, as those with the roots of a cubic.
    const LARGE: i64 = 100;
    let x = &func.args()[0];
    let touching = a2(c, x, &diff(c, shift, p)?);
    if !has(&touching, p) {
        return Ok(vec![]);
    }
    let values = || -> Result<Vec<Vec<Expr>>> {
        let flags = SolveFlags {
            check: false,
            any_branch: true,
            ..SolveFlags::default()
        };
        let mut out = vec![];
        for at in solve_for(c, &touching, p, flags)? {
            let value = subs(c, &a2(c, &m2(c, x, p), shift), p, &at)?;
            if has(&at, p) || has_infinity(&value) || c.count_ops(&value) > LARGE {
                continue;
            }
            // `(1 - x**2)*sqrt(1/(1 - x**2))` is `sqrt(1 - x**2)` or its negative.
            let square = simplify(c, &powi(c, &value, 2))?;
            let root = sqrt(c, &square);
            let value = simplify(c, &value)?;
            let mut forms = vec![vec![value.clone()]];
            if c.count_ops(&root) < c.count_ops(&value) {
                forms.insert(0, vec![neg(c, &root), root]);
            }
            for form in &mut forms {
                for value in form {
                    *value = super::util::eq(c, func, value)?;
                }
            }
            out.extend(forms);
            out.push(vec![]);
        }
        Ok(out)
    };
    let values = super::reduction::attempt(super::reduction::INVERSION, values)?;
    let mut found = vec![];
    // The first form that solves the equation, for each slope.
    for forms in values.unwrap_or_default().split(Vec::is_empty) {
        found.extend(
            forms
                .iter()
                .map(|form| super::branches::holding(c, residual, func, form.clone()))
                .find(|form| !form.is_empty())
                .unwrap_or_default(),
        );
    }
    let mut out: Vec<Expr> = vec![];
    for s in found {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

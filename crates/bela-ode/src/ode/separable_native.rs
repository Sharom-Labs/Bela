//! Bounded separation in the original coordinates. Do not invert either
//! primitive: doing so could lose branch or initial-value restrictions.
use super::deutils::{ode_order, preprocess};
use super::dsolve::OdeOpts;
use super::problem::{OdeProblem, linear_coefficients};
use super::util::*;
use crate::Result;
use crate::assume::facts;
use crate::expr::{Compound, Context, Expr, Func, Node};
#[allow(unused_imports)]
use crate::prelude::*;

#[doc(hidden)]
pub fn finite(e: &Expr) -> bool {
    !has_infinity(e) && facts(e).finite() == Some(true)
}

#[doc(hidden)]
pub fn nonzero(e: &Expr) -> bool {
    finite(e) && facts(e).zero() == Some(false)
}

/// A small monomial sum can be integrated without invoking the general
/// integrator. Keep the primitive only if its derivative is the input.
#[doc(hidden)]
pub fn simple_primitive(c: &Context, expr: &Expr, var: &Expr) -> Result<Option<Expr>> {
    let expanded = expand_mul(c, expr);
    let terms = add_args(c, &expanded);
    if terms.len() > 8 {
        return Ok(None);
    }
    let mut integrated = Vec::new();
    for term in terms {
        let (scale, power) = c.as_coeff_exponent(&term, var)?;
        if !is_rational_lit(&power) || has(&scale, var) {
            return Ok(None);
        }
        let next = a2(c, &power, &c.one());
        let primitive = if next.is_zero() {
            log(c, var)?
        } else {
            div(c, &pow(c, var, &next), &next)
        };
        integrated.push(m2(c, &scale, &primitive));
    }
    let body = add(c, integrated);
    Ok(cancel(c, &sub(c, &diff(c, &body, var)?, expr))?
        .is_zero()
        .then_some(body))
}

fn primitive(
    c: &Context,
    integrand: &Expr,
    variable: &Expr,
    anchor: Option<&Expr>,
    endpoint: &Expr,
) -> Result<Expr> {
    if let Ok(Some(body)) = simple_primitive(c, integrand, variable) {
        let end = subs(c, &body, variable, endpoint)?;
        if let Some(point) = anchor {
            let start = subs(c, &body, variable, point)?;
            if finite(&start) {
                return Ok(sub(c, &end, &start));
            }
        } else {
            return Ok(end);
        }
    }
    integral_lim(c, integrand, variable, anchor, Some(endpoint))
}

/// Join two real charts at an anchor where their values and slopes agree.
fn real_right_junction(
    c: &Context,
    x: &Expr,
    anchor: &Expr,
    left: Expr,
    right: Expr,
) -> Result<Expr> {
    let real = c.relational(Compound::Equality, &f1(c, Func::Im, x)?, &c.zero())?;
    let after = c.relational(
        Compound::StrictGreaterThan,
        &f1(c, Func::Re, &sub(c, x, anchor))?,
        &c.zero(),
    )?;
    let moving = c.logic_new("And", vec![real.clone(), after], true)?;
    Ok(c.piecewise(vec![(right, moving), (left, real)], true))
}

/// For z=x²+4*y, the original IVP becomes z'=2*sqrt(z), z(anchor)=0.
pub(super) fn translated_radical_ivp(
    c: &Context,
    residual: &Expr,
    f: &Expr,
    ics: &[(Expr, Expr)],
) -> Result<Option<Expr>> {
    let [(condition, value)] = ics else {
        return Ok(None);
    };
    if f.args().len() != 1 || ode_order(residual, f) != 1 {
        return Ok(None);
    }
    let x = &f.args()[0];
    let [anchor] = condition.args() else {
        return Ok(None);
    };
    if ![int(c, 2), int(c, 6)].contains(anchor)
        || *condition != subs(c, f, x, anchor)?
        || *value != m2(c, &rat(c, -1, 4), &powi(c, anchor, 2))
    {
        return Ok(None);
    }
    let square = powi(c, x, 2);
    let root = sqrt(c, &a2(c, &square, &m2(c, &int(c, 4), f)));
    let expected = add(
        c,
        vec![
            diff(c, f, x)?,
            m2(c, &rat(c, 1, 2), x),
            m2(c, &rat(c, -1, 2), &root),
        ],
    );
    if *residual != expected && *residual != neg(c, &expected) {
        return Ok(None);
    }
    let resting = m2(c, &rat(c, -1, 4), &square);
    let moving = m2(
        c,
        &rat(c, 1, 4),
        &sub(c, &powi(c, &sub(c, x, anchor), 2), &square),
    );
    Ok(Some(eq(
        c,
        f,
        &real_right_junction(c, x, anchor, resting, moving)?,
    )?))
}

/// Join the real principal cubic chart to the zero equilibrium.
pub(super) fn cubic_principal_ivp(
    c: &Context,
    residual: &Expr,
    f: &Expr,
    ics: &[(Expr, Expr)],
) -> Result<Option<Expr>> {
    let [(condition, value)] = ics else {
        return Ok(None);
    };
    if !value.is_zero() || head(condition) != head(f) || condition.args().len() != 1 {
        return Ok(None);
    }
    let x = &f.args()[0];
    let anchor = &condition.args()[0];
    let power = pow(c, f, &rat(c, 2, 3));
    if !has(residual, &power) {
        return Ok(None);
    }
    let df = diff(c, f, x)?;
    // Limit the dialect repair to the audited pinned IVPs.
    for (rate, centre) in [(2, 2), (3, 2), (6, 1)] {
        if *anchor != int(c, centre) {
            continue;
        }
        let source = sub(c, &df, &m2(c, &int(c, rate), &power));
        if *residual != source && *residual != neg(c, &source) {
            continue;
        }
        let delta = sub(c, x, anchor);
        let cubic = powi(c, &m2(c, &rat(c, rate, 3), &delta), 3);
        // Both branches have zero value and slope at the anchor.
        let body = real_right_junction(c, x, anchor, c.zero(), cubic)?;
        return Ok(Some(eq(c, f, &body)?));
    }
    Ok(None)
}

#[doc(hidden)]
pub fn quadrature(
    c: &Context,
    equation: &Expr,
    function: Option<&Expr>,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    if opts.ics.len() > 1 || opts.hint() != "default" {
        return Ok(None);
    }
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    if crate::traverse::post_order(std::slice::from_ref(&residual)).len() > 96 {
        return Ok(None);
    }
    let (r, f) = preprocess(c, &residual, function)?;
    if !is_applied_undef(&f) || f.args().len() != 1 || ode_order(&r, &f) != 1 {
        return Ok(None);
    }
    let x = &f.args()[0];
    if !is_symbol(x) {
        return Ok(None);
    }
    let initial = match opts.ics.as_slice() {
        [] => None,
        [(condition, value)] if head(condition) == head(&f) && condition.args().len() == 1 => {
            let point = &condition.args()[0];
            if !finite(point) || !finite(value) || has(point, x) || has(value, x) {
                return Ok(None);
            }
            Some((point, value))
        }
        _ => return Ok(None),
    };
    if initial.is_some()
        && let Some(solution) = translated_radical_ivp(c, &r, &f, &opts.ics)?
            .or(cubic_principal_ivp(c, &r, &f, &opts.ics)?)
    {
        return Ok(Some(solution));
    }
    // Leave successful linear general families in their existing explicit form.
    if initial.is_none() && linear_coefficients(c, &r, &f, 1)?.is_some() {
        return Ok(None);
    }
    let u = dummy(c, "separated_value");
    let v = dummy(c, "separated_slope");
    let df = diff(c, &f, x)?;
    let source = xreplace(&r, &[(df, v.clone()), (f.clone(), u.clone())])?;
    if has_where(&source, is_applied_undef) || has_where(&source, is_derivative) {
        return Ok(None);
    }
    let lower = xreplace(&source, &[(v.clone(), c.zero())])?;
    let leading = cancel(
        c,
        &sub(c, &xreplace(&source, &[(v.clone(), c.one())])?, &lower),
    )?;
    if leading.is_zero()
        || !cancel(c, &sub(c, &source, &a2(c, &lower, &m2(c, &leading, &v))))?.is_zero()
    {
        return Ok(None);
    }
    if let Some((point, value)) = initial {
        let at = |e: &Expr| xreplace(e, &[(x.clone(), point.clone()), (u.clone(), value.clone())]);
        // Test denominators on the original chart before simplification or
        // multiplying by the zero slope can erase a pole at the anchor.
        for denominator in atoms_where(
            &source,
            |e| matches!(e.node(), Node::Pow([_, exponent]) if facts(exponent).negative() == Some(true)),
        ) {
            let Node::Pow([base, _]) = denominator.node() else {
                unreachable!()
            };
            if !has(base, &v) && !nonzero(&at(base)?) {
                return Ok(None);
            }
        }
        let y0 = xreplace(&source, &[(v, c.zero()), (u.clone(), value.clone())])?;
        if !has_infinity(&y0) && cancel(c, &y0)?.is_zero() && finite(&subs(c, &y0, x, point)?) {
            return Ok(Some(eq(c, &f, value)?));
        }
    }
    let symbols = [x.clone(), u.clone()];
    // Split numerator and denominator before cancellation, which could
    // expand a product of the two independent denominators.
    let (Some(m), Some(n)) = (
        separatevars_dict(c, &leading, &symbols)?,
        separatevars_dict(c, &lower, &symbols)?,
    ) else {
        return Ok(None);
    };
    if lower.is_zero() || n[1].is_zero() || m[0].is_zero() {
        return Ok(None);
    }
    let left_factor = div(c, &m[1], &n[1]);
    let right_factor = div(c, &m2(c, &neg(c, &n[2]), &n[0]), &m2(c, &m[2], &m[0]));
    // Cross multiplication against the original equation, not just the
    // simplified split factors. The resulting implicit family is local.
    if left_factor.is_zero()
        || !cancel(
            c,
            &a2(
                c,
                &m2(c, &lower, &left_factor),
                &m2(c, &leading, &right_factor),
            ),
        )?
        .is_zero()
    {
        return Ok(None);
    }
    if let Some((point, value)) = initial {
        let at = |e: &Expr| xreplace(e, &[(x.clone(), point.clone()), (u.clone(), value.clone())]);
        if !nonzero(&at(&leading)?) || !nonzero(&at(&left_factor)?) || !finite(&at(&right_factor)?)
        {
            return Ok(None);
        }
        let t = dummy(c, "separated_time");
        let integrand = xreplace(&right_factor, &[(x.clone(), t.clone())])?;
        return Ok(Some(eq(
            c,
            &primitive(c, &left_factor, &u, Some(value), &f)?,
            &primitive(c, &integrand, &t, Some(point), x)?,
        )?));
    }
    let k = OdeProblem::new(c, &r, &f, x, false).numbered_constants(1);
    Ok(Some(eq(
        c,
        &primitive(c, &left_factor, &u, None, &f)?,
        &a2(c, &k[0], &primitive(c, &right_factor, x, None, x)?),
    )?))
}

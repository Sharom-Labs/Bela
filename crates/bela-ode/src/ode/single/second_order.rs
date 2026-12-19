//! The second order linear solvers with special-function solutions:
//! `2nd_linear_bessel` and `2nd_linear_airy`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Matched;
use crate::Result;
use crate::expr::{Expr, Func};
use crate::ode::problem::OdeProblem;
use crate::ode::series::is_polynomial_all;
use crate::ode::util::*;

pub(super) fn bessel_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let mut eq = p.eq_high_order_free()?;
    let f = &p.func;
    let order = p.order();
    let x = &p.sym;
    let df = p.df(1)?;
    let d2f = p.df(2)?;
    let a = wild(c, "a", &[f.clone(), df.clone()])?;
    let b = wild(c, "b", &[x.clone(), f.clone(), df.clone()])?;
    let a4 = wild(c, "a4", &[x.clone(), f.clone(), df.clone()])?;
    let b4 = wild(c, "b4", &[x.clone(), f.clone(), df.clone()])?;
    let c4 = wild(c, "c4", &[x.clone(), f.clone(), df.clone()])?;
    let d4 = wild(c, "d4", &[x.clone(), f.clone(), df.clone()])?;
    let a3 = wild(c, "a3", &[f.clone(), df.clone(), d2f.clone()])?;
    let b3 = wild(c, "b3", &[f.clone(), df.clone(), d2f.clone()])?;
    let c3 = wild(c, "c3", &[f.clone(), df.clone(), d2f.clone()])?;
    let deq = add(c, vec![m2(c, &a3, &d2f), m2(c, &b3, &df), m2(c, &c3, f)]);
    let gens = [d2f.clone(), df.clone(), f.clone()];
    let mut r = mtch(c, &collect(c, &eq, &gens, None)?, &deq)?;
    if order == 2 {
        if let Some(m) = &r {
            if !m.0.iter().all(|(_, v)| is_polynomial_all(c, v)) {
                let (n, _) = numer_denom(c, &eq);
                eq = expand(c, &n)?;
                r = mtch(c, &collect(c, &eq, &gens, None)?, &deq)?;
            }
        }
    }
    let Some(r) = r else { return Ok(None) };
    let (mut ra3, mut rb3, mut rc3) = (get0(c, &r, &a3), get0(c, &r, &b3), get0(c, &r, &c3));
    if ra3.is_zero() {
        return Ok(None);
    }
    let pat = m2(c, &a4, &pow(c, &sub(c, x, &b), &b4));
    let Some(coeff_) = mtch(c, &factor(c, &ra3)?, &pat)? else {
        return Ok(None);
    };
    if get0(c, &coeff_, &b4).is_zero() {
        return Ok(None);
    }
    let point = get0(c, &coeff_, &b);
    if !point.is_zero() {
        let xp = a2(c, x, &point);
        ra3 = simplify(c, &subs(c, &ra3, x, &xp)?)?;
        rb3 = simplify(c, &subs(c, &rb3, x, &xp)?)?;
        rc3 = simplify(c, &subs(c, &rc3, x, &xp)?)?;
    }
    let scale = m2(
        c,
        &get0(c, &coeff_, &a4),
        &pow(c, x, &a2(c, &int(c, -2), &get0(c, &coeff_, &b4))),
    );
    let _ra3 = cancel(c, &div(c, &ra3, &scale))?;
    let rb3 = cancel(c, &div(c, &rb3, &scale))?;
    let rc3 = cancel(c, &div(c, &rc3, &scale))?;
    let Some(coeff1) = mtch(c, &factor(c, &rb3)?, &m2(c, &a4, x))? else {
        return Ok(None);
    };
    let Some(coeff2_) = mtch(c, &expand(c, &rc3)?, &sub(c, &a, &b))? else {
        return Ok(None);
    };
    let pat2 = m2(c, &powi(c, &c4, 2), &pow(c, x, &m2(c, &int(c, 2), &a4)));
    let Some(coeff2) = mtch(c, &factor(c, &get0(c, &coeff2_, &a))?, &pat2)? else {
        return Ok(None);
    };
    let bb = get0(c, &coeff2_, &b);
    let n = if bb.is_zero() {
        c.zero()
    } else {
        let Some(m) = mtch(c, &factor(c, &bb)?, &powi(c, &d4, 2))? else {
            return Err(crate::Error::Type(
                "'NoneType' object is not subscriptable".into(),
            ));
        };
        get0(c, &m, &d4)
    };
    Ok(Some(Matched::Bessel {
        n,
        a4: get0(c, &coeff2, &c4),
        d4: get0(c, &coeff2, &a4),
        c4: get0(c, &coeff1, &a4),
        b4: point,
    }))
}

pub(super) fn bessel_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let c = &p.c;
    let x = &p.sym;
    let Matched::Bessel { n, a4, c4, d4, b4 } = m else {
        unreachable!()
    };
    // At d4=0 the Bessel change of variable degenerates. The normalized
    // equation is shifted Euler, not the limit of a Bessel function at a
    // constant argument. Verify the match against the original operator.
    if d4.is_zero() || a4.is_zero() {
        let z = sub(c, x, b4);
        let h = div(c, &sub(c, &c.one(), c4), &int(c, 2));
        let q = if d4.is_zero() {
            sub(c, &powi(c, a4, 2), &powi(c, n, 2))
        } else {
            neg(c, &powi(c, n, 2))
        };
        let discriminant = sub(c, &powi(c, &h, 2), &q);
        if !is_rational_lit(&discriminant) {
            return not_impl("degenerate Bessel equation with undetermined indicial roots");
        }
        let Some(coeff) = p.linear_coefficients(&p.eq_preprocessed()?, &p.func, 2)? else {
            return not_impl("degenerate Bessel match did not reproduce the ODE");
        };
        let [a0, a1, a2coef] = coeff.terms.as_slice() else {
            unreachable!()
        };
        let square = powi(c, &z, 2);
        if a2coef.is_zero()
            || !coeff.rhs.is_zero()
            || !cancel(c, &sub(c, &m2(c, &z, a1), &m2(c, c4, a2coef)))?.is_zero()
            || !cancel(c, &sub(c, &m2(c, &square, a0), &m2(c, &q, a2coef)))?.is_zero()
        {
            return not_impl("degenerate Bessel match did not reproduce the ODE");
        }
        let cs = p.numbered_constants(2);
        let delta = sqrt(c, &discriminant);
        let (u, v) = if delta.is_zero() {
            let u = pow(c, &z, &h);
            let v = m2(c, &u, &f1(c, Func::Log, &z)?);
            (u, v)
        } else {
            (
                pow(c, &z, &sub(c, &h, &delta)),
                pow(c, &z, &a2(c, &h, &delta)),
            )
        };
        return Ok(vec![eq(
            c,
            &p.func,
            &a2(c, &m2(c, &cs[0], &u), &m2(c, &cs[1], &v)),
        )?]);
    }
    let n = sqrt(
        c,
        &a2(
            c,
            &powi(c, n, 2),
            &m2(c, &rat(c, 1, 4), &powi(c, &sub(c, c4, &c.one()), 2)),
        ),
    );
    let cs = p.numbered_constants(2);
    let arg = div(c, &m2(c, a4, &pow(c, x, d4)), d4);
    let order = div(c, &n, d4);
    let j = func(c, Func::Besselj, &[order.clone(), arg.clone()])?;
    let y = func(c, Func::Bessely, &[order, arg])?;
    let expo = div(c, &sub(c, &c.one(), c4), &int(c, 2));
    let body = m2(
        c,
        &pow(c, x, &expo),
        &a2(c, &m2(c, &cs[0], &j), &m2(c, &cs[1], &y)),
    );
    let body = subs(c, &body, x, &sub(c, x, b4))?;
    Ok(vec![eq(c, &p.func, &body)?])
}

/// `y'' + A*x**k*y = 0`, including symbolic and fractional exponents.
pub(super) fn bessel_transform_match(p: &OdeProblem) -> Result<Option<Matched>> {
    if p.order() != 2 {
        return Ok(None);
    }
    let c = &p.c;
    let equation = p.eq_high_order_free()?;
    let Some(coefficients) = p.linear_coefficients(&equation, &p.func, 2)? else {
        return Ok(None);
    };
    if coefficients.terms[2].is_zero()
        || !coefficients.terms[1].is_zero()
        || !coefficients.rhs.is_zero()
    {
        return Ok(None);
    }
    let coefficient = cancel(c, &div(c, &coefficients.terms[0], &coefficients.terms[2]))?;
    let amplitude = wild(c, "A_sym", std::slice::from_ref(&p.sym))?;
    let exponent = wild(c, "k_sym", std::slice::from_ref(&p.sym))?;
    let pattern = m2(c, &amplitude, &pow(c, &p.sym, &exponent));
    let Some(matched) = mtch(c, &coefficient, &pattern)? else {
        return Ok(None);
    };
    let amplitude = get0(c, &matched, &amplitude);
    let exponent = get0(c, &matched, &exponent);
    if crate::assume::facts(&a2(c, &exponent, &int(c, 2))).zero() == Some(true)
        || crate::assume::facts(&amplitude).zero() == Some(true)
        || crate::assume::facts(&amplitude).finite() == Some(false)
        || crate::assume::facts(&exponent).finite() == Some(false)
    {
        return Ok(None);
    }
    Ok(Some(Matched::BesselTransform {
        amplitude,
        exponent,
    }))
}

pub(super) fn bessel_transform_solution(p: &OdeProblem, matched: &Matched) -> Result<Vec<Expr>> {
    let Matched::BesselTransform {
        amplitude,
        exponent,
    } = matched
    else {
        unreachable!()
    };
    let c = &p.c;
    let denominator = a2(c, exponent, &int(c, 2));
    let order = div(c, &c.one(), &denominator);
    let power = div(c, &denominator, &int(c, 2));
    // Squaring z' must give A*x**k. Abs(A), as used upstream, silently
    // solves the wrong differential equation for negative/complex A.
    let argument = div(
        c,
        &mul(
            c,
            vec![int(c, 2), sqrt(c, amplitude), pow(c, &p.sym, &power)],
        ),
        &denominator,
    );
    let constants = p.numbered_constants(2);
    let first = func(c, Func::Besselj, &[order.clone(), argument.clone()])?;
    let second = func(c, Func::Bessely, &[order, argument])?;
    let body = m2(
        c,
        &sqrt(c, &p.sym),
        &a2(
            c,
            &m2(c, &constants[0], &first),
            &m2(c, &constants[1], &second),
        ),
    );
    Ok(vec![eq(c, &p.func, &body)?])
}

pub(super) fn airy_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let eq = p.eq_high_order_free()?;
    let f = &p.func;
    let order = p.order();
    let x = &p.sym;
    let df = p.df(1)?;
    let a4 = wild(c, "a4", &[x.clone(), f.clone(), df.clone()])?;
    let b4 = wild(c, "b4", &[x.clone(), f.clone(), df])?;
    let Some(m) = p.linear_coefficients(&eq, f, order)? else {
        return Ok(None);
    };
    if order == 2 && !m.terms[2].is_zero() && crate::assume::facts(&m.terms[1]).zero() == Some(true)
    {
        let q = cancel(c, &div(c, &m.terms[0], &m.terms[2]))?;
        if let Some(rn) = mtch(c, &q, &a2(c, &a4, &m2(c, &b4, x)))? {
            let mm = get0(c, &rn, &b4);
            if !mm.is_zero() {
                return Ok(Some(Matched::Airy {
                    b: get0(c, &rn, &a4),
                    m: mm,
                    forcing: cancel(c, &div(c, &neg(c, &m.rhs), &m.terms[2]))?,
                }));
            }
        }
    }
    Ok(None)
}

pub(super) fn airy_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let c = &p.c;
    let x = &p.sym;
    let Matched::Airy { b, m, forcing } = m else {
        unreachable!()
    };
    let cs = p.numbered_constants(2);
    let cbrt = |e: &Expr| pow(c, e, &rat(c, 1, 3));
    let arg = if crate::assume::facts(m).positive() == Some(true) {
        sub(
            c,
            &div(c, &neg(c, b), &powi(c, &cbrt(m), 2)),
            &m2(c, &cbrt(m), x),
        )
    } else {
        let nm = neg(c, m);
        a2(
            c,
            &div(c, &neg(c, b), &powi(c, &cbrt(&nm), 2)),
            &m2(c, &cbrt(&nm), x),
        )
    };
    let ai = f1(c, Func::Airyai, &arg)?;
    let bi = f1(c, Func::Airybi, &arg)?;
    let mut constants = cs;
    if !forcing.is_zero() {
        // W(Ai(z), Bi(z)) with respect to x is z'/pi.  In particular,
        // matching the Airy operator is not permission to drop its forcing.
        let scale = div(c, &c.special(crate::expr::Special::Pi), &diff(c, &arg, x)?);
        constants[0] = sub(
            c,
            &constants[0],
            &m2(c, &scale, &integral(c, &m2(c, &bi, forcing), x)?),
        );
        constants[1] = a2(
            c,
            &constants[1],
            &m2(c, &scale, &integral(c, &m2(c, &ai, forcing), x)?),
        );
    }
    Ok(vec![eq(
        c,
        &p.func,
        &a2(c, &m2(c, &constants[0], &ai), &m2(c, &constants[1], &bi)),
    )?])
}

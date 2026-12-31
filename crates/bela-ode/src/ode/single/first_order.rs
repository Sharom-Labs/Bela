//! `SinglePatternODESolver` and the solvers that match the ODE against a
//! pattern: `1st_exact`, `1st_linear`, `almost_linear`, `Bernoulli`,
//! `Riccati_special_minus2`, `separable`, `separable_reduced`, `Liouville`
//! and `2nd_nonlinear_autonomous_conserved` (the homogeneous-coefficient
//! hints share the matching and verify in `homogeneous`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::homogeneous;
use super::{Matched, has_wild};
use crate::Result;
use crate::assume::facts;
use crate::expr::{Expr, Func};
use crate::ode::hints::Hint;
use crate::ode::problem::OdeProblem;
use crate::ode::util::*;

/// The wilds of a pattern solver (`_wilds`).
pub(super) fn wilds(p: &OdeProblem, hint: Hint) -> Result<Vec<Expr>> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    let df = p.df(1)?;
    let w = |n: &str, ex: &[Expr]| wild(c, n, ex);
    use Hint::*;
    Ok(match hint {
        FirstExact => vec![w("P", std::slice::from_ref(&df))?, w("Q", &[df])?],
        FirstLinear => vec![
            w("P", std::slice::from_ref(fx))?,
            w("Q", &[fx.clone(), df])?,
        ],
        AlmostLinear => vec![w("P", std::slice::from_ref(&df))?, w("Q", &[df])?],
        Bernoulli => vec![
            w("P", std::slice::from_ref(fx))?,
            w("Q", std::slice::from_ref(fx))?,
            w("n", &[x.clone(), fx.clone(), df])?,
        ],
        RiccatiSpecial => {
            let ex = [x.clone(), fx.clone(), df.clone(), c.zero()];
            vec![
                w("a", &ex)?,
                w("b", &ex)?,
                w("c", &ex[..3])?,
                w("d", &ex[..3])?,
            ]
        }
        SecondNonlinearAutonomousConserved => {
            vec![w("fy", &[c.zero(), df, p.df(2)?])?]
        }
        Liouville => vec![
            w("d", &[df.clone(), p.df(2)?])?,
            w("e", std::slice::from_ref(&df))?,
            w("k", &[df])?,
        ],
        Separable
        | SeparableReduced
        | HomogeneousCoeffBest
        | HomogeneousCoeffSubsIndepDivDep
        | HomogeneousCoeffSubsDepDivIndep
        | LinearCoefficients => vec![w("d", &[df.clone(), p.df(2)?])?, w("e", &[df])?],
        _ => unreachable!("not a pattern solver"),
    })
}

/// The pattern (`_equation`) built from the wilds.
fn equation(p: &OdeProblem, hint: Hint, w: &[Expr]) -> Result<Expr> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    let df = p.df(1)?;
    use Hint::*;
    Ok(match hint {
        FirstExact
        | Separable
        | SeparableReduced
        | HomogeneousCoeffBest
        | HomogeneousCoeffSubsIndepDivDep
        | HomogeneousCoeffSubsDepDivIndep
        | LinearCoefficients => a2(c, &w[0], &m2(c, &w[1], &df)),
        FirstLinear => add(c, vec![df, m2(c, &w[0], fx), neg(c, &w[1])]),
        AlmostLinear => a2(c, &m2(c, &w[0], &df), &w[1]),
        Bernoulli => add(
            c,
            vec![
                df,
                m2(c, &w[0], fx),
                neg(c, &m2(c, &w[1], &pow(c, fx, &w[2]))),
            ],
        ),
        RiccatiSpecial => add(
            c,
            vec![
                m2(c, &w[0], &df),
                m2(c, &w[1], &powi(c, fx, 2)),
                mul(c, vec![w[2].clone(), fx.clone(), powi(c, x, -1)]),
                m2(c, &w[3], &powi(c, x, -2)),
            ],
        ),
        SecondNonlinearAutonomousConserved => a2(c, &p.df(2)?, &w[0]),
        Liouville => add(
            c,
            vec![
                m2(c, &w[0], &p.df(2)?),
                m2(c, &w[1], &powi(c, &df, 2)),
                m2(c, &w[2], &df),
            ],
        ),
        _ => unreachable!("not a pattern solver"),
    })
}

/// `SinglePatternODESolver._matches`, then the hint's `_verify`.
pub(super) fn pattern_match(p: &OdeProblem, hint: Hint) -> Result<Option<Matched>> {
    let c = &p.c;
    let order = p.order();
    if order != 1 && order != 2 {
        return Ok(None);
    }
    let mut eq = p.eq_expanded()?;
    let fx = &p.func;
    let df = p.df(order)?;
    let w = wilds(p, hint)?;
    let pattern = equation(p, hint, &w)?;
    if !has_wild(&coeff(c, &pattern, &df)) {
        eq = expand(c, &div(c, &eq, &coeff(c, &eq, &df)))?;
    }
    let eq = collect_func(c, &eq, &[p.df(1)?, fx.clone()], |e| cancel(c, e))?;
    let Some(m) = mtch(c, &eq, &pattern)? else {
        return Ok(None);
    };
    let vals: Vec<Expr> = w.iter().map(|wi| get0(c, &m, wi)).collect();
    verify(p, hint, vals)
}

fn verify(p: &OdeProblem, hint: Hint, vals: Vec<Expr>) -> Result<Option<Matched>> {
    use Hint::*;
    match hint {
        FirstExact => exact_verify(p, vals),
        AlmostLinear => almost_linear_verify(p, vals),
        Separable => separable_verify(p, vals),
        SeparableReduced => homogeneous::separable_reduced_verify(p, vals),
        SecondNonlinearAutonomousConserved => {
            Ok(p.is_autonomous()?.then_some(Matched::Wilds(vals)))
        }
        Liouville => liouville_verify(p, vals),
        HomogeneousCoeffBest
        | HomogeneousCoeffSubsIndepDivDep
        | HomogeneousCoeffSubsDepDivIndep => homogeneous::homogeneous_verify(p, hint, vals),
        LinearCoefficients => homogeneous::linear_coefficients_verify(p, vals),
        _ => Ok(Some(Matched::Wilds(vals))),
    }
}

fn exact_verify(p: &OdeProblem, vals: Vec<Expr>) -> Result<Option<Matched>> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let y = dummy(c, "y");
    let mut m = subs(c, &vals[0], fx, &y)?;
    let mut n = subs(c, &vals[1], fx, &y)?;
    let numerator = cancel(c, &sub(c, &diff(c, &m, &y)?, &diff(c, &n, x)?))?;
    if facts(&numerator).zero() == Some(true) {
        return Ok(Some(Matched::Wilds(vals)));
    }
    let factor_n = cancel(c, &div(c, &numerator, &n))?;
    let factor_m = cancel(c, &div(c, &neg(c, &numerator), &m))?;
    let (factor, var) = if !has_free(c, &factor_n, &y) {
        (factor_n, x.clone())
    } else if !has_free(c, &factor_m, x) {
        (factor_m, y.clone())
    } else {
        return Ok(None);
    };
    let factor = exp(c, &integral(c, &factor, &var)?)?;
    m = m2(c, &m, &factor);
    n = m2(c, &n, &factor);
    Ok(Some(Matched::Wilds(vec![
        c.put_back(&m, &y, fx)?,
        c.put_back(&n, &y, fx)?,
    ])))
}

fn almost_linear_verify(p: &OdeProblem, vals: Vec<Expr>) -> Result<Option<Matched>> {
    let c = &p.c;
    let fx = &p.func;
    let a = &vals[0];
    let (cc, b) = if is_add(&vals[1]) {
        as_independent(c, &vals[1], std::slice::from_ref(fx), None)
    } else {
        (c.zero(), vals[1].clone())
    };
    let db = diff(c, &b, fx)?;
    if !db.is_zero() && !has(&simplify(c, &div(c, &db, a))?, fx) {
        let ft = c.factor_terms(&b, false, false, true);
        let ly = as_independent(c, &ft, std::slice::from_ref(fx), Some(false)).1;
        let ax = div(c, a, &diff(c, &ly, fx)?);
        let cx = neg(c, &cc);
        let bx = div(c, &ft, &ly);
        return Ok(Some(Matched::AlmostLinear { ly, ax, bx, cx }));
    }
    Ok(None)
}

fn separable_verify(p: &OdeProblem, vals: Vec<Expr>) -> Result<Option<Matched>> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    let y = dummy(c, "y");
    let d = separatevars(c, &subs(c, &vals[0], fx, &y)?)?;
    let e = separatevars(c, &subs(c, &vals[1], fx, &y)?)?;
    let syms = [x.clone(), y.clone()];
    let (Some(m1), Some(m2_)) = (
        separatevars_dict(c, &d, &syms)?,
        separatevars_dict(c, &e, &syms)?,
    ) else {
        return Ok(None);
    };
    let arr = |v: Vec<Expr>| -> [Expr; 3] { [v[0].clone(), v[1].clone(), v[2].clone()] };
    Ok(Some(Matched::Separable {
        m1: arr(m1),
        m2: arr(m2_),
        y,
        fx: fx.clone(),
    }))
}

fn liouville_verify(p: &OdeProblem, vals: Vec<Expr>) -> Result<Option<Matched>> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    let y = dummy(c, "y");
    let g = subs(c, &simplify(c, &div(c, &vals[1], &vals[0]))?, fx, &y)?;
    let h = subs(c, &simplify(c, &div(c, &vals[2], &vals[0]))?, fx, &y)?;
    if has_free(c, &h, &y) || has_free(c, &g, x) {
        return Ok(None);
    }
    Ok(Some(Matched::Liouville { g, h, y }))
}

/// Integrate an affine logarithmic exact form before inverting it.
/// Differentiating Integral(M, x) with respect to y before evaluation
/// can lose the y-dependent constant chosen by the x integrator.
fn affine_log_exact(p: &OdeProblem, m: &Expr, n: &Expr, y: &Expr) -> Result<Option<Expr>> {
    let c = &p.c;
    let x = &p.sym;
    if !is_func(n, Func::Log) {
        return Ok(None);
    }
    let (a, b) = numer_denom(c, &together(c, &n.args()[0])?);
    let shift = sub(c, &a, y);
    if has(&shift, y) || has(&b, y) || diff(c, &shift, x)? != c.one() || diff(c, &b, x)? != c.one()
    {
        return Ok(None);
    }
    // F = a*(log(a/b) - 1): verify both components before using it.
    let potential = m2(c, &a, &sub(c, n, &c.one()));
    if !cancel(c, &sub(c, &diff(c, &potential, x)?, m))?.is_zero()
        || !cancel(c, &sub(c, &diff(c, &potential, y)?, n))?.is_zero()
    {
        return Ok(None);
    }
    // With w = log(a/b) - 1 and F = exp(C1), w*exp(w) = exp(C1-1)/b.
    let k = p.numbered_constants(1).pop().unwrap();
    let arg = mul(
        c,
        vec![exp(c, &int(c, -1))?, exp(c, &k)?, div(c, &c.one(), &b)],
    );
    let w = f1(c, Func::LambertW, &arg)?;
    let body = sub(c, &m2(c, &b, &exp(c, &a2(c, &w, &c.one()))?), &shift);
    Ok(Some(eq(c, &p.func, &expand_mul(c, &body))?))
}

/// `_get_general_solution` of the pattern solvers above.
pub(super) fn solution(
    p: &OdeProblem,
    hint: Hint,
    m: &Matched,
    integral_hint: bool,
) -> Result<Vec<Expr>> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    use Hint::*;
    let one_constant = || p.numbered_constants(1).pop().unwrap();
    match (hint, m) {
        (FirstExact, Matched::Wilds(v)) => {
            let c1 = one_constant();
            let y = dummy(c, "y");
            let m = subs(c, &v[0], fx, &y)?;
            let n = subs(c, &v[1], fx, &y)?;
            if !integral_hint && let Ok(Some(answer)) = affine_log_exact(p, &m, &n, &y) {
                return Ok(vec![answer]);
            }
            // When N is independent of the dependent variable, integrate
            // it first. Otherwise an unevaluated x-antiderivative of M can
            // hide its y derivative and lose the N dy term entirely.
            if !integral_hint && !has(&n, &y) {
                let ny = m2(c, &n, &y);
                let correction = cancel(c, &sub(c, &m, &diff(c, &ny, x)?))?;
                if !has(&correction, &y) {
                    // The same at y = 0, with the integral of the factor as it
                    // is in N: another form of it can have another constant.
                    let correction = if has_integral(&m) {
                        subs(c, &m, &y, &c.zero())?
                    } else {
                        correction
                    };
                    let potential = a2(c, &m2(c, &n, fx), &integral(c, &correction, x)?);
                    return Ok(vec![eq(c, &potential, &c1)?]);
                }
            }
            let im = integral(c, &m, x)?;
            let inner = a2(c, &im, &integral(c, &sub(c, &n, &diff(c, &im, &y)?), &y)?);
            Ok(vec![eq(c, &subs_obj(c, &inner, &y, fx)?, &c1)?])
        }
        (FirstLinear, Matched::Wilds(v)) => {
            let c1 = one_constant();
            let (pp, q) = (&v[0], &v[1]);
            let ip = integral(c, pp, x)?;
            let inner = a2(c, &c1, &integral(c, &m2(c, q, &exp(c, &ip)?), x)?);
            Ok(vec![eq(c, fx, &m2(c, &inner, &exp(c, &neg(c, &ip))?))?])
        }
        (AlmostLinear, Matched::AlmostLinear { ly, ax, bx, cx }) => {
            let c1 = one_constant();
            let ib = integral(c, &div(c, bx, ax), x)?;
            let inner = a2(
                c,
                &c1,
                &integral(c, &m2(c, &div(c, cx, ax), &exp(c, &ib)?), x)?,
            );
            Ok(vec![eq(c, ly, &m2(c, &inner, &exp(c, &neg(c, &ib))?))?])
        }
        (Bernoulli, Matched::Wilds(v)) => {
            let c1 = one_constant();
            let (pp, q, n) = (&v[0], &v[1], &v[2]);
            if n.is_one() {
                let r = a2(c, &c1, &integral(c, &sub(c, q, pp), x)?);
                return Ok(vec![eq(c, &log(c, fx)?, &r)?]);
            }
            let ip = integral(c, pp, x)?;
            let one_n = sub(c, &c.one(), n);
            let inner_int = integral(
                c,
                &mul(
                    c,
                    vec![q.clone(), exp(c, &m2(c, &neg(c, n), &ip))?, exp(c, &ip)?],
                ),
                x,
            )?;
            let lhs = pow(c, fx, &one_n);
            let first = sub(c, &c1, &m2(c, &sub(c, n, &c.one()), &inner_int));
            let rhs = m2(c, &first, &exp(c, &m2(c, &neg(c, &one_n), &ip))?);
            Ok(vec![eq(c, &lhs, &rhs)?])
        }
        (RiccatiSpecial, Matched::Wilds(v)) => {
            let c1 = one_constant();
            let (a, b, cc, d) = (&v[0], &v[1], &v[2], &v[3]);
            let a_c = sub(c, a, cc);
            let mu = sqrt(
                c,
                &sub(
                    c,
                    &mul(c, vec![int(c, 4), d.clone(), b.clone()]),
                    &powi(c, &a_c, 2),
                ),
            );
            let targ = a2(
                c,
                &mul(
                    c,
                    vec![mu.clone(), powi(c, &m2(c, &int(c, 2), a), -1), log(c, x)?],
                ),
                &c1,
            );
            let num = sub(c, &a_c, &m2(c, &mu, &f1(c, Func::Tan, &targ)?));
            let den = mul(c, vec![int(c, 2), b.clone(), x.clone()]);
            Ok(vec![eq(c, fx, &div(c, &num, &den))?])
        }
        (SecondNonlinearAutonomousConserved, Matched::Wilds(v)) => {
            let u = dummy(c, "u");
            let g = subs(c, &v[0], fx, &u)?;
            let cs = p.numbered_constants(2);
            let inside = a2(c, &m2(c, &int(c, -2), &integral(c, &g, &u)?), &cs[0]);
            let lhs = integral_lim(c, &powi(c, &sqrt(c, &inside), -1), &u, None, Some(fx))?;
            Ok(vec![
                eq(c, &lhs, &a2(c, &cs[1], x))?,
                eq(c, &lhs, &sub(c, &cs[1], x))?,
            ])
        }
        (Liouville, Matched::Liouville { g, h, y }) => {
            let cs = p.numbered_constants(2);
            let int1 = integral_lim(c, &exp(c, &integral(c, g, y)?)?, y, None, Some(fx))?;
            let int2 = integral(c, &exp(c, &neg(c, &integral(c, h, x)?))?, x)?;
            let lhs = add(c, vec![int1, m2(c, &cs[0], &int2), cs[1].clone()]);
            Ok(vec![eq(c, &lhs, &c.zero())?])
        }
        (
            Separable | SeparableReduced,
            Matched::Separable {
                m1,
                m2: n2,
                y,
                fx: fy,
            },
        ) => {
            let c1 = one_constant();
            // m[0] is the x part, m[1] the y part, m[2] the coefficient
            let lhs_f = div(c, &m2(c, &n2[2], &n2[1]), &m1[1]);
            let int = integral_lim(c, &lhs_f, y, None, Some(fy))?;
            let rhs_f = div(c, &m2(c, &neg(c, &m1[2]), &m1[0]), &n2[0]);
            Ok(vec![eq(c, &int, &a2(c, &integral(c, &rhs_f, x)?, &c1))?])
        }
        _ => unreachable!("mismatched solver data"),
    }
}

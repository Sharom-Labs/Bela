//! The `n`th order linear solvers: constant coefficients (homogeneous,
//! undetermined coefficients, variation of parameters) and the
//! Cauchy-Euler equations.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::Matched;
use crate::Result;
use crate::expr::Expr;
use crate::ode::hints::Hint;
use crate::ode::nonhomogeneous::*;
use crate::ode::problem::{LinearCoeffs, OdeProblem};
use crate::ode::util::*;

/// Whether `e` (a node of the forcing) is evaluated differently once
/// `x = exp(t)` is assumed positive: piecewise and non-smooth functions, and
/// non-integer powers of anything but `x` itself (`sqrt(x**2)`). Principal
/// powers `x**a` and `log(x)` stay valid under `t = log(x)` for every x.
fn not_analytic_under_exp_chart(e: &Expr, x: &Expr) -> bool {
    use crate::expr::Func as F;
    const NON_SMOOTH: [F; 14] = [
        F::Piecewise,
        F::Abs,
        F::Sign,
        F::Heaviside,
        F::DiracDelta,
        F::Max,
        F::Min,
        F::Re,
        F::Im,
        F::Arg,
        F::Conjugate,
        F::Floor,
        F::Ceiling,
        F::Frac,
    ];
    if NON_SMOOTH.iter().any(|f| is_func(e, *f)) {
        return true;
    }
    if is_pow(e) {
        let args = e.args();
        return args[0] != *x && has(&args[0], x) && !is_integer_lit(&args[1]);
    }
    false
}

/// Whether no coefficient `r[i]` (`i >= 0`) has `x`.
fn constant_coeffs(r: &LinearCoeffs, x: &Expr) -> bool {
    !r.terms.iter().any(|t| has(t, x))
}

/// The Euler-scaled coefficients `x**order/r[order]*r[i]`.
fn euler_scaled(p: &OdeProblem, m: &LinearCoeffs, order: usize) -> LinearCoeffs {
    let c = &p.c;
    let factor = div(c, &powi(c, &p.sym, order as i64), &m.terms[order]);
    LinearCoeffs {
        terms: m.terms.iter().map(|t| m2(c, &factor, t)).collect(),
        rhs: m2(c, &factor, &m.rhs),
    }
}

pub(super) fn linear_match(p: &OdeProblem, hint: Hint) -> Result<Option<Matched>> {
    let c = &p.c;
    let x = &p.sym;
    let fx = &p.func;
    let order = p.order();
    use Hint::*;
    match hint {
        NthLinearConstantCoeffHomogeneous
        | NthLinearConstantCoeffVariationOfParameters
        | NthLinearConstantCoeffUndeterminedCoefficients => {
            let eq = p.eq_high_order_free()?;
            let Some(r) = p.linear_coefficients(&eq, fx, order)? else {
                return Ok(None);
            };
            if order == 0 || !constant_coeffs(&r, x) {
                return Ok(None);
            }
            match hint {
                NthLinearConstantCoeffHomogeneous => {
                    Ok(r.rhs.is_zero().then_some(Matched::Linear(r)))
                }
                NthLinearConstantCoeffVariationOfParameters => {
                    Ok((!r.rhs.is_zero()).then_some(Matched::Linear(r)))
                }
                _ => {
                    if r.rhs.is_zero() {
                        return Ok(None);
                    }
                    let eq_homogeneous = sub(c, &eq, &r.rhs);
                    let m =
                        undetermined_coefficients_match(c, &r.rhs, x, Some((fx, &eq_homogeneous)))?;
                    Ok(m.map(|trialset| Matched::Undetermined { r, trialset }))
                }
            }
        }
        _ => {
            let eq = if hint == NthLinearEulerEqNonhomogeneousUndeterminedCoefficients {
                p.eq_high_order_free()?
            } else {
                p.eq_preprocessed()?
            };
            if order == 0 {
                return Ok(None);
            }
            let Some(m) = p.linear_coefficients(&eq, fx, order)? else {
                return Ok(None);
            };
            let r = euler_scaled(p, &m, order);
            for (i, t) in r.terms.iter().enumerate() {
                if !test_term(c, t, fx, i)? {
                    return Ok(None);
                }
            }
            match hint {
                NthLinearEulerEqHomogeneous => Ok(r.rhs.is_zero().then_some(Matched::Linear(r))),
                NthLinearEulerEqNonhomogeneousVariationOfParameters => {
                    Ok((!r.rhs.is_zero()).then_some(Matched::Linear(r)))
                }
                _ => {
                    // x = exp(t) covers only the positive half-line. For an
                    // unrestricted variable it can decide a Piecewise condition
                    // and discard forcing on another part of the original domain.
                    // The variation-of-parameters hint keeps the original branches.
                    //
                    // The same holds for every forcing term that is not one
                    // analytic expression on the whole domain (Abs, sign,
                    // Heaviside, Max, ...), and for powers such as
                    // `sqrt(x**2)`: after x = exp(t) the `posify` below
                    // evaluates them as if x > 0 (|x| = x, sign(x) = 1), which
                    // gives a wrong primitive for x < 0. Such forcing is left to
                    // the other solvers unless x is known positive.
                    if r.rhs.is_zero()
                        || (crate::assume::facts(x).positive() != Some(true)
                            && preorder(&r.rhs)
                                .iter()
                                .any(|e| has_free(c, e, x) && not_analytic_under_exp_chart(e, x)))
                    {
                        return Ok(None);
                    }
                    let e = subs(c, &r.rhs, x, &exp(c, x)?)?;
                    let (e, re) = posify(c, &e)?;
                    let e = subs_dict(c, &e, &re)?;
                    let m = undetermined_coefficients_match(c, &e, x, None)?;
                    Ok(m.map(|_| Matched::Linear(r)))
                }
            }
        }
    }
}

pub(super) fn solution(
    p: &OdeProblem,
    hint: Hint,
    m: &Matched,
    simplify_flag: bool,
) -> Result<Vec<Expr>> {
    let c = &p.c;
    let fx = &p.func;
    let x = &p.sym;
    let order = p.order();
    use Hint::*;
    let homogeneous = |r: &LinearCoeffs| -> Result<(Vec<Expr>, Vec<CollectTerm>, Expr)> {
        let (roots, collectterms) = const_characteristic_eq_sols(c, r, fx, order)?;
        let constants = p.numbered_constants(roots.len());
        let rhs = add(
            c,
            constants
                .iter()
                .zip(&roots)
                .map(|(a, b)| m2(c, a, b))
                .collect(),
        );
        Ok((roots, collectterms, eq(c, fx, &rhs)?))
    };
    match (hint, m) {
        (NthLinearConstantCoeffHomogeneous, Matched::Linear(r)) => {
            let (_, collectterms, mut gsol) = homogeneous(r)?;
            if simplify_flag {
                gsol = simplified_sol(c, &gsol, fx, collectterms)?;
            }
            Ok(vec![gsol])
        }
        (NthLinearConstantCoeffVariationOfParameters, Matched::Linear(r)) => {
            let eq = p.eq_high_order_free()?;
            let (roots, collectterms, homogen) = homogeneous(r)?;
            let mut sol = solve_variation_of_parameters(
                c,
                &eq,
                fx,
                &roots,
                &homogen,
                order,
                r,
                simplify_flag,
            )?;
            if simplify_flag {
                sol = simplified_sol(c, &sol, fx, collectterms)?;
            }
            Ok(vec![sol])
        }
        (NthLinearConstantCoeffUndeterminedCoefficients, Matched::Undetermined { r, trialset }) => {
            let (roots, collectterms, homogen) = homogeneous(r)?;
            let mut sol =
                solve_undetermined_coefficients(c, &p.eq, fx, order, &roots, &homogen, trialset)?;
            if simplify_flag {
                sol = simplified_sol(c, &sol, fx, collectterms)?;
            }
            Ok(vec![sol])
        }
        (NthLinearEulerEqHomogeneous, Matched::Linear(r)) => {
            Ok(vec![euler_characteristic_eq_sols(c, &p.eq, fx, r)?.0])
        }
        (NthLinearEulerEqNonhomogeneousVariationOfParameters, Matched::Linear(r)) => {
            let (homogen, roots) = euler_characteristic_eq_sols(c, &p.eq, fx, r)?;
            let mut r = r.clone();
            r.rhs = div(c, &r.rhs, &r.terms[order]);
            let sol = solve_variation_of_parameters(
                c,
                &p.eq,
                fx,
                &roots,
                &homogen,
                order,
                &r,
                simplify_flag,
            )?;
            let hr = rhs(&homogen);
            let out = a2(c, &hr, &m2(c, &sub(c, &rhs(&sol), &hr), &r.terms[order]));
            Ok(vec![eq(c, fx, &out)?])
        }
        (NthLinearEulerEqNonhomogeneousUndeterminedCoefficients, Matched::Linear(r)) => {
            let f = head(fx).unwrap();
            let symbol = dummy(c, "x");
            let mut chareq = c.zero();
            for (i, t) in r.terms.iter().enumerate() {
                let d = diffn(c, &pow(c, x, &symbol), x, i)?;
                let term = mul(c, vec![t.clone(), d, pow(c, x, &neg(c, &symbol))]);
                chareq = a2(c, &chareq, &expand(c, &term)?);
            }
            let poly = c.poly_new(&chareq, std::slice::from_ref(&symbol), None)?;
            let deg = c.poly_degree(&poly, 0).unwrap_or(0).max(0) as usize;
            let mut neweq = c.zero();
            for i in 1..=deg {
                let k = coeff(c, &chareq, &powi(c, &symbol, i as i64));
                neweq = a2(c, &neweq, &m2(c, &k, &diffn(c, fx, x, i)?));
            }
            let indep = as_independent(c, &chareq, std::slice::from_ref(&symbol), Some(true)).0;
            if !indep.is_zero() {
                neweq = a2(c, &neweq, &m2(c, &indep, fx));
            }
            let e = subs(c, &r.rhs, x, &exp(c, x)?)?;
            let (e, re) = posify(c, &e)?;
            neweq = a2(c, &neweq, &subs_dict(c, &e, &re)?);
            let prob = OdeProblem::new(c, &neweq, fx, x, true);
            let Some(mm) = super::try_match(&prob, NthLinearConstantCoeffUndeterminedCoefficients)?
            else {
                return Err(crate::Error::NotImplemented(format!(
                    "nth_linear_constant_coeff_undetermined_coefficients solver cannot solve:\n{}",
                    sstr(&neweq)
                )));
            };
            let sol = solution(
                &prob,
                NthLinearConstantCoeffUndeterminedCoefficients,
                &mm,
                simplify_flag,
            )?
            .remove(0);
            let lx = log(c, x)?;
            let sol = subs(c, &sol, x, &lx)?;
            let flx = apply(c, &f, std::slice::from_ref(&lx))?;
            let sol = subs(c, &sol, &flx, fx)?;
            Ok(vec![expand(c, &sol)?])
        }
        _ => unreachable!("mismatched solver data"),
    }
}

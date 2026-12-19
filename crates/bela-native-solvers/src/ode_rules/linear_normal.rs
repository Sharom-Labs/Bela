//! Exact normal-form reduction for a subset of inhomogeneous linear ODEs.

use bela_core::Result;
use bela_core::{Context, Expr, Func};
use bela_ode::ode::deutils::{ode_order, preprocess};
use bela_ode::ode::initial_data::second_order_initial_data;
use bela_ode::ode::problem::OdeProblem;
use bela_ode::ode::subscheck::sub_func_doit;
use bela_ode::ode::util::*;

/// Try `y = g*u`, where `g'/g = -p/2` and the reduced coefficient
/// `q - p'/2 - p²/4` is constant. Return `None` outside this method's scope.
/// The result is local on a regular interval; no boundary data are applied.
pub(super) fn second_order_normal_form(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
) -> Result<Option<Expr>> {
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 {
        return Ok(None);
    }
    let x = &f.args()[0];
    if !is_symbol(x) {
        return Ok(None);
    }
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coeff) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, leading] = coeff.terms.as_slice() else {
        return Ok(None);
    };
    if *leading == c.zero() || coeff.rhs == c.zero() {
        return Ok(None);
    }
    let p = cancel(c, &div(c, a1, leading))?;
    let q = cancel(c, &div(c, a0, leading))?;
    // Leave already constant-coefficient equations to the existing solver.
    if !has(&p, x) {
        return Ok(None);
    }
    let h = div(c, &p, &c.integer(2));
    let k = cancel(c, &sub(c, &sub(c, &q, &diff(c, &h, x)?), &m2(c, &h, &h)))?;
    if has(&k, x) {
        return Ok(None);
    }
    let primitive = integrate(c, &h, x)?;
    if has_where(&primitive, is_integral)
        || cancel(c, &sub(c, &diff(c, &primitive, x)?, &h))? != c.zero()
    {
        return Ok(None);
    }
    let g = exp(c, &neg(c, &primitive))?;
    let (u, v, w) = if k == c.zero() {
        (c.one(), x.clone(), c.one())
    } else {
        // Only accept a numeric k so the basis cannot coalesce on an
        // exceptional parameter stratum. Use real exponentials for k < 0.
        let bela_core::expr::Node::Number(value) = k.node() else {
            return Ok(None);
        };
        if value.is_negative() {
            let omega = sqrt(c, &neg(c, &k));
            let angle = m2(c, &omega, x);
            (
                exp(c, &angle)?,
                exp(c, &neg(c, &angle))?,
                m2(c, &c.integer(-2), &omega),
            )
        } else {
            let omega = sqrt(c, &k);
            let angle = m2(c, &omega, x);
            (
                c.func(Func::Cos, std::slice::from_ref(&angle))?,
                c.func(Func::Sin, &[angle])?,
                omega,
            )
        }
    };
    // For polynomial forcing the transformed constant-coefficient
    // operator has a triangular finite inverse. Prefer it to quadratures.
    let forcing = cancel(c, &div(c, &neg(c, &coeff.rhs), &m2(c, leading, &g)))?;
    let constants = problem.numbered_constants(2);
    if let Some(particular) = polynomial_particular(c, &forcing, &k, x)? {
        let body = add(
            c,
            vec![
                m2(c, &constants[0], &u),
                m2(c, &constants[1], &v),
                particular,
            ],
        );
        return Ok(Some(eq(c, &f, &m2(c, &g, &body))?));
    }
    let forcing = div(c, &forcing, &w);
    let left = sub(c, &constants[0], &integral(c, &m2(c, &v, &forcing), x)?);
    let right = a2(c, &constants[1], &integral(c, &m2(c, &u, &forcing), x)?);
    let y = m2(c, &g, &a2(c, &m2(c, &u, &left), &m2(c, &v, &right)));
    Ok(Some(eq(c, &f, &y)?))
}

/// A bounded undetermined-coefficients solve for u'' + k*u = R(x).
fn polynomial_particular(c: &Context, r: &Expr, k: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if !c
        .is_expr_kind(
            r,
            std::slice::from_ref(x),
            bela_core::build::predicates::ExprKind::Polynomial,
        )
        .unwrap_or(false)
    {
        return Ok(None);
    }
    let mut derivative = r.clone();
    let mut particular = c.zero();
    for j in 0..=6 {
        if derivative.is_zero() {
            let residual = sub(
                c,
                &a2(c, &diffn(c, &particular, x, 2)?, &m2(c, k, &particular)),
                r,
            );
            return Ok(cancel(c, &residual)?.is_zero().then_some(particular));
        }
        if k.is_zero() {
            // Taylor coefficients of the forcing at zero, integrated twice.
            let value = subs(c, &derivative, x, &c.zero())?;
            if has_infinity(&value) {
                return Ok(None);
            }
            let degree = (j + 2) as i64;
            let factorial = (1..=degree).product::<i64>();
            particular = a2(
                c,
                &particular,
                &div(c, &m2(c, &value, &powi(c, x, degree)), &int(c, factorial)),
            );
            derivative = diff(c, &derivative, x)?;
        } else {
            let term = div(c, &derivative, &powi(c, k, j as i64 + 1));
            particular = if j % 2 == 0 {
                a2(c, &particular, &term)
            } else {
                sub(c, &particular, &term)
            };
            derivative = diffn(c, &derivative, x, 2)?;
        }
    }
    Ok(None)
}

/// Reduction of order using a homogeneous solution established by exact
/// substitution. No search result is accepted based on a numerical fit.
pub(super) fn second_order_reduction(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
) -> Result<Option<Expr>> {
    second_order_reduction_impl(c, equation, func, &[])
}

pub(super) fn second_order_reduction_ivp(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
    opts: &super::dsolve::OdeOpts,
) -> Result<Option<Expr>> {
    if opts.ics.len() != 2 || opts.hint() != "default" {
        return Ok(None);
    }
    second_order_reduction_impl(c, equation, func, &opts.ics)
}

fn second_order_reduction_impl(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
    ics: &[(Expr, Expr)],
) -> Result<Option<Expr>> {
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 || !is_symbol(&f.args()[0]) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coeff) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, a2coef] = coeff.terms.as_slice() else {
        return Ok(None);
    };
    if a2coef.is_zero() || coeff.rhs.is_zero() || !coeff.terms.iter().any(|e| has(e, x)) {
        return Ok(None);
    }
    let initial = if ics.is_empty() {
        None
    } else {
        let Some(data) = second_order_initial_data(c, &f, x, ics)? else {
            return Ok(None);
        };
        Some(data)
    };
    let apply_operator = |g: &Expr| -> Result<Expr> {
        cancel(
            c,
            &add(
                c,
                vec![
                    m2(c, a2coef, &diffn(c, g, x, 2)?),
                    m2(c, a1, &diff(c, g, x)?),
                    m2(c, a0, g),
                ],
            ),
        )
    };
    let mut candidates = vec![c.one(), x.clone(), powi(c, x, 2), div(c, &c.one(), x)];
    if initial.is_some() {
        // In an Euler chart translated away from the origin, vanishing of
        // the affine first-derivative coefficient gives a candidate centre.
        // The same substitution certificate below decides whether the
        // translated monomials really are homogeneous solutions.
        let slope = diff(c, a1, x)?;
        if !has(&slope, x) && bela_core::assume::facts(&slope).nonzero() == Some(true) {
            let z = cancel(c, &div(c, a1, &slope))?;
            if z != *x {
                candidates.extend([z.clone(), powi(c, &z, 2)]);
            }
        }
    }
    for rate in [-2, -1, 1, 2] {
        let exponential = exp(c, &m2(c, &int(c, rate), x))?;
        let scaled = m2(c, x, &exponential);
        if initial.is_some() {
            let l0 = apply_operator(&exponential)?;
            if !l0.is_zero() {
                let shift = cancel(c, &div(c, &neg(c, &apply_operator(&scaled)?), &l0))?;
                if !has(&shift, x) && !has_infinity(&shift) {
                    candidates.push(m2(c, &a2(c, x, &shift), &exponential));
                }
            }
        }
        candidates.extend([
            exponential.clone(),
            scaled,
            m2(c, &powi(c, x, 2), &exponential),
        ]);
    }
    for g in candidates {
        if !apply_operator(&g)?.is_zero() {
            continue;
        }
        let p = cancel(c, &div(c, a1, a2coef))?;
        let primitive = integrate(c, &p, x)?;
        if has_where(&primitive, is_integral)
            || !cancel(c, &sub(c, &diff(c, &primitive, x)?, &p))?.is_zero()
        {
            return Ok(None);
        }
        // y=g*v, (mu*v')'=mu*b/(a2*g), mu=g^2 exp(integral(p)).
        let mu = m2(c, &powi(c, &g, 2), &exp(c, &primitive)?);
        let rhs = cancel(
            c,
            &div(c, &m2(c, &mu, &neg(c, &coeff.rhs)), &m2(c, a2coef, &g)),
        )?;
        if let Some((point, value, slope)) = &initial {
            let at = |e: &Expr| subs(c, e, x, point);
            let nonzero_finite = |e: &Expr| {
                let facts = bela_core::assume::facts(e);
                facts.nonzero() == Some(true) && facts.finite() == Some(true)
            };
            let g0 = at(&g)?;
            let mu0 = at(&mu)?;
            if !nonzero_finite(&g0) || !nonzero_finite(&mu0) || !nonzero_finite(&at(a2coef)?) {
                continue;
            }
            let centre_values = [&rhs, a0, a1, &coeff.rhs]
                .into_iter()
                .map(at)
                .collect::<Result<Vec<_>>>()?;
            if centre_values
                .iter()
                .any(|e| bela_core::assume::facts(e).finite() != Some(true))
            {
                continue;
            }
            let v0 = div(c, value, &g0);
            let v1 = div(c, &sub(c, slope, &m2(c, &at(&diff(c, &g, x)?)?, &v0)), &g0);
            let anchored = |expr: &Expr| -> Result<Expr> {
                let t = dummy(c, "ivp");
                let integrand = subs(c, expr, x, &t)?;
                integral_lim(c, &integrand, &t, Some(point), Some(x))
            };
            let dv = div(c, &a2(c, &m2(c, &mu0, &v1), &anchored(&rhs)?), &mu);
            let body = m2(c, &g, &a2(c, &v0, &anchored(&dv)?));
            return Ok(Some(eq(c, &f, &body)?));
        }
        let constants = problem.numbered_constants(2);
        let dv = div(c, &a2(c, &constants[1], &integral(c, &rhs, x)?), &mu);
        let y = m2(c, &g, &a2(c, &constants[0], &integral(c, &dv, x)?));
        return Ok(Some(eq(c, &f, &y)?));
    }
    Ok(None)
}

/// Retry with the monic residual, avoiding spurious common factors from
/// clearing denominators in the compatibility matcher. The two strategies
/// use the existing coefficient engine, not recursive default dispatch.
pub(super) fn second_order_monic_constant(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
) -> Result<Option<Expr>> {
    use bela_ode::ode::hints::Hint;
    use bela_ode::ode::single::{general_solution, try_match};

    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 || !is_symbol(&f.args()[0]) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coeff) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, leading] = coeff.terms.as_slice() else {
        return Ok(None);
    };
    if leading.is_zero() || coeff.rhs.is_zero() {
        return Ok(None);
    }
    let p = cancel(c, &div(c, a1, leading))?;
    let q = cancel(c, &div(c, a0, leading))?;
    if has(&p, x) || has(&q, x) {
        return Ok(None);
    }
    let forcing = expand(c, &div(c, &coeff.rhs, leading))?;
    let normalized = add(
        c,
        vec![
            diffn(c, &f, x, 2)?,
            m2(c, &p, &diff(c, &f, x)?),
            m2(c, &q, &f),
            forcing,
        ],
    );
    let monic = OdeProblem::new(c, &normalized, &f, x, false);
    for hint in [
        Hint::NthLinearConstantCoeffUndeterminedCoefficients,
        Hint::NthLinearConstantCoeffVariationOfParameters,
    ] {
        if let Ok(Some(matched)) = try_match(&monic, hint)
            && let Ok(solutions) = general_solution(&monic, hint, &matched, false)
            && let [solution] = solutions.as_slice()
            && is_eq(solution)
            && lhs(solution) == f
        {
            let check = sub_func_doit(c, &residual, &f, &rhs(solution))?;
            if cancel(c, &expand(c, &check)?)?.is_zero() {
                return Ok(Some(solution.clone()));
            }
        }
    }
    Ok(None)
}

/// A monomial coordinate z=x^m with z' nonzero on the local interval.
/// Admit only a constant potential and polynomial forcing in that coordinate.
pub(super) fn second_order_power_chart(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
) -> Result<Option<Expr>> {
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 || !is_symbol(&f.args()[0]) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coef) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, a2coef] = coef.terms.as_slice() else {
        return Ok(None);
    };
    if a2coef.is_zero() || coef.rhs.is_zero() {
        return Ok(None);
    }
    for m in [2, 3] {
        let z = powi(c, x, m);
        let dz = diff(c, &z, x)?;
        let first = a2(c, &m2(c, a2coef, &diff(c, &dz, x)?), &m2(c, a1, &dz));
        if !cancel(c, &first)?.is_zero() {
            continue;
        }
        let leading = m2(c, a2coef, &powi(c, &dz, 2));
        let k = cancel(c, &div(c, a0, &leading))?;
        let Some(value) = k.as_number() else {
            continue;
        };
        // This elementary chart uses a real exponential fundamental pair.
        if !is_rational_lit(&k) || !value.is_negative() {
            continue;
        }
        let forcing = expand(c, &cancel(c, &div(c, &neg(c, &coef.rhs), &leading))?)?;
        let t = dummy(c, "power_chart");
        let mut terms = Vec::new();
        for term in add_args(c, &forcing) {
            let (scale, power) = c.as_coeff_exponent(&term, x)?;
            let Some(power) = power.as_number().and_then(num_to_i64) else {
                break;
            };
            if has(&scale, x) || power < 0 || power % m != 0 || power / m > 10 {
                break;
            }
            terms.push(m2(c, &scale, &powi(c, &t, power / m)));
        }
        let polynomial = add(c, terms);
        if !cancel(
            c,
            &sub(
                c,
                &xreplace(&polynomial, &[(t.clone(), z.clone())])?,
                &forcing,
            ),
        )?
        .is_zero()
        {
            continue;
        }
        let Some(particular) = polynomial_particular(c, &polynomial, &k, &t)? else {
            continue;
        };
        let constants = problem.numbered_constants(2);
        let phase = m2(c, &sqrt(c, &neg(c, &k)), &z);
        let body = add(
            c,
            vec![
                m2(c, &constants[0], &exp(c, &phase)?),
                m2(c, &constants[1], &exp(c, &neg(c, &phase))?),
                xreplace(&particular, &[(t, z)])?,
            ],
        );
        let check = sub_func_doit(c, &residual, &f, &body)?;
        if cancel(c, &expand(c, &check)?)?.is_zero() {
            return Ok(Some(eq(c, &f, &body)?));
        }
    }
    Ok(None)
}

/// Look for an exact reduction y = g*(C1 + C2*w) using elementary
/// coefficient atoms as local coordinates. Both witnesses are substituted
/// into the original operator; a nonconstant w ensures independence.
pub(super) fn second_order_elementary_basis(
    c: &Context,
    equation: &Expr,
    func: Option<&Expr>,
) -> Result<Option<Expr>> {
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func)?;
    if f.args().len() != 1 || !is_symbol(&f.args()[0]) || ode_order(&residual, &f) != 2 {
        return Ok(None);
    }
    let x = &f.args()[0];
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coeff) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    if !coeff.rhs.is_zero() || coeff.terms[2].is_zero() {
        return Ok(None);
    }
    let mut multipliers = vec![c.one(), sqrt(c, x)];
    let mut coordinates = vec![x.clone()];
    let mut elementary = false;
    for atom in atoms_where(&residual, |e| {
        matches!(
            e.node(),
            bela_core::expr::Node::Func(Func::Sin | Func::Cos | Func::Log, _)
        ) && e.args() == [x.clone()]
    }) {
        elementary = true;
        match atom.node() {
            bela_core::expr::Node::Func(Func::Sin, _) => coordinates.push(f1(c, Func::Cos, x)?),
            bela_core::expr::Node::Func(Func::Cos, _) => coordinates.push(f1(c, Func::Sin, x)?),
            bela_core::expr::Node::Func(Func::Log, _) => multipliers.push(atom),
            _ => unreachable!(),
        }
    }
    if !elementary {
        return Ok(None);
    }
    let solves = |g: &Expr| -> Result<bool> {
        let check = sub_func_doit(c, &residual, &f, g)?;
        Ok(cancel(c, &expand(c, &check)?)?.is_zero())
    };
    for g in multipliers {
        if !solves(&g)? {
            continue;
        }
        for w in &coordinates {
            let second = m2(c, &g, w);
            if solves(&second)? {
                let constants = problem.numbered_constants(2);
                let body = a2(c, &m2(c, &constants[0], &g), &m2(c, &constants[1], &second));
                return Ok(Some(eq(c, &f, &body)?));
            }
        }
    }
    Ok(None)
}

/// Variation of parameters in a monomial Bessel chart on x>0.
pub(super) fn second_order_bessel_forced(
    c: &Context,
    equation: &Expr,
    func_: Option<&Expr>,
) -> Result<Option<Expr>> {
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, func_)?;
    if f.args().len() != 1 || ode_order(&residual, &f) != 2 || !is_symbol(&f.args()[0]) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let problem = OdeProblem::new(c, &residual, &f, x, false);
    let Some(coef) = problem.linear_coefficients(&residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, leading] = coef.terms.as_slice() else {
        return Ok(None);
    };
    if leading.is_zero() || coef.rhs.is_zero() {
        return Ok(None);
    }
    let b = cancel(c, &div(c, &m2(c, x, a1), leading))?;
    if !is_rational_lit(&b) {
        return Ok(None);
    }
    let q = cancel(c, &div(c, a0, leading))?;
    let (a, k) = c.as_coeff_exponent(&q, x)?;
    if !is_rational_lit(&a)
        || !is_rational_lit(&k)
        || bela_core::assume::facts(&a).positive() != Some(true)
        || !cancel(c, &sub(c, &q, &m2(c, &a, &pow(c, x, &k))))?.is_zero()
    {
        return Ok(None);
    }
    let m = div(c, &a2(c, &k, &int(c, 2)), &int(c, 2));
    if k.is_zero() || bela_core::assume::facts(&m).positive() != Some(true) {
        return Ok(None);
    }
    let d = div(c, &sub(c, &c.one(), &b), &int(c, 2));
    let z = div(c, &m2(c, &sqrt(c, &a), &pow(c, x, &m)), &m);
    let nu = div(c, &d, &m);
    let gauge = pow(c, x, &d);
    let u = m2(
        c,
        &gauge,
        &func(c, Func::Besselj, &[nu.clone(), z.clone()])?,
    );
    let v = m2(c, &gauge, &func(c, Func::Bessely, &[nu, z])?);
    // W(Jν(z),Yν(z))=2/(πz); the pullback and gauge give 2m*x**(-b)/π.
    let inverse_w = div(
        c,
        &m2(c, &c.special(bela_core::expr::Special::Pi), &pow(c, x, &b)),
        &m2(c, &int(c, 2), &m),
    );
    let forcing = cancel(c, &div(c, &neg(c, &coef.rhs), leading))?;
    let weight = m2(c, &inverse_w, &forcing);
    let constants = problem.numbered_constants(2);
    let left = sub(c, &constants[0], &integral(c, &m2(c, &v, &weight), x)?);
    let right = a2(c, &constants[1], &integral(c, &m2(c, &u, &weight), x)?);
    Ok(Some(eq(
        c,
        &f,
        &a2(c, &m2(c, &u, &left), &m2(c, &v, &right)),
    )?))
}

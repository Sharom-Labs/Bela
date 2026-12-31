//! Riccati equations through the linear equation of second order.
//!
//! With `f = -(v'/v + (b1 + b2'/b2)/2)/b2` the equation
//! `f' = b0 + b1*f + b2*f**2` becomes `v'' = a*v`. The families of `a` solved
//! here have Airy, Bessel, or confluent hypergeometric solutions; for other
//! rational `a` the solvers of linear equations are asked.
#[allow(unused_imports)]
use crate::prelude::*;

use super::normal_a;
use crate::Result;
use crate::expr::{Context, Expr, Func};
use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
use crate::ode::problem::OdeProblem;
use crate::ode::util::*;

/// Two independent solutions `v1`, `v2` of `v'' = a*v`, up to a common factor:
/// `v'/v = offset + scale*(C1*slopes[0] + C2*slopes[1])/(C1*values[0] + C2*values[1])`.
struct Pair {
    values: [Expr; 2],
    slopes: [Expr; 2],
    scale: Expr,
    offset: Expr,
}

impl Pair {
    fn shifted(self, c: &Context, x: &Expr, by: &Expr) -> Result<Pair> {
        if by.is_zero() {
            return Ok(self);
        }
        let to = sub(c, x, by);
        let at = |e: &Expr| subs(c, e, x, &to);
        Ok(Pair {
            values: [at(&self.values[0])?, at(&self.values[1])?],
            slopes: [at(&self.slopes[0])?, at(&self.slopes[1])?],
            scale: at(&self.scale)?,
            offset: at(&self.offset)?,
        })
    }
}

/// `[b0, b1, b2]` of `f' = b0 + b1*f + b2*f**2` for any coefficients free of
/// `f`, with `b2` not zero.
fn coefficients(p: &OdeProblem) -> Result<Option<[Expr; 3]>> {
    let c = &p.c;
    let (y, d) = (dummy(c, "y"), dummy(c, "d"));
    let e = subs(c, &p.eq, &p.df(1)?, &d)?;
    let e = expand(c, &subs(c, &e, &p.func, &y)?)?;
    let leading = diff(c, &e, &d)?;
    if leading.is_zero() || has(&leading, &y) || has(&leading, &d) {
        return Ok(None);
    }
    let rest = subs(c, &e, &d, &c.zero())?;
    let half = rat(c, 1, 2);
    let first = diff(c, &rest, &y)?;
    let second = expand(c, &diff(c, &first, &y)?)?;
    if has(&second, &y) || applied_undefs(&second).len() + applied_undefs(&rest).len() > 0 {
        return Ok(None);
    }
    let over = |e: Expr| -> Result<Expr> { cancel(c, &neg(c, &div(c, &e, &leading))) };
    let b2 = over(m2(c, &half, &second))?;
    if b2.is_zero() || crate::assume::facts(&b2).zero() == Some(true) {
        return Ok(None);
    }
    let b1 = over(expand(c, &subs(c, &first, &y, &c.zero())?)?)?;
    let b0 = over(subs(c, &rest, &y, &c.zero())?)?;
    let found = [b0, b1, b2];
    Ok((!found.iter().any(|b| has(b, &y) || has_infinity(b))).then_some(found))
}

/// The terms `coefficient * x**power` of `e`, if it is a sum of such.
fn power_terms(c: &Context, e: &Expr, x: &Expr) -> Option<Vec<(Expr, Expr)>> {
    let mut out: Vec<(Expr, Expr)> = vec![];
    for t in add_args(c, e) {
        let (mut factor, mut power) = (vec![], c.zero());
        for u in mul_args(c, &t) {
            if !has_free(c, &u, x) {
                factor.push(u);
                continue;
            }
            let (base, exponent) = base_exp(c, &u);
            if base != *x || has_free(c, &exponent, x) {
                return None;
            }
            power = a2(c, &power, &exponent);
        }
        collect_term(c, &mut out, mul(c, factor), power);
    }
    Some(out)
}

/// The terms `coefficient * exp(rate*x)` of `e`, if it is a sum of such.
fn exponential_terms(c: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<(Expr, Expr)>>> {
    let mut out: Vec<(Expr, Expr)> = vec![];
    for t in add_args(c, e) {
        let (mut factor, mut rate) = (vec![], c.zero());
        for u in mul_args(c, &t) {
            if !has_free(c, &u, x) {
                factor.push(u);
                continue;
            }
            let exponent = if is_func(&u, Func::Exp) {
                u.args()[0].clone()
            } else {
                let (base, exponent) = base_exp(c, &u);
                if has_free(c, &base, x) {
                    return Ok(None);
                }
                m2(c, &exponent, &log(c, &base)?)
            };
            let slope = expand(c, &diff(c, &exponent, x)?)?;
            if has_free(c, &slope, x) {
                return Ok(None);
            }
            factor.push(exp(c, &subs(c, &exponent, x, &c.zero())?)?);
            rate = a2(c, &rate, &slope);
        }
        collect_term(c, &mut out, mul(c, factor), rate);
    }
    Ok(Some(out))
}

fn collect_term(c: &Context, out: &mut Vec<(Expr, Expr)>, factor: Expr, key: Expr) {
    match out.iter_mut().find(|(_, k)| *k == key) {
        Some((f, _)) => *f = a2(c, f, &factor),
        None => out.push((factor, key)),
    }
}

fn hypergeometric(c: &Context, upper: &[Expr], lower: Expr, z: &Expr) -> Result<Expr> {
    func(
        c,
        Func::Hyper,
        &[tuple(c, upper.to_vec()), tuple(c, vec![lower]), z.clone()],
    )
}

fn is_positive(e: &Expr) -> bool {
    crate::assume::facts(e).positive() == Some(true)
}

/// Whether `e` may be a nonzero integer or zero, where the two solutions by
/// `±e` are not two solutions.
fn may_be_integer(e: &Expr) -> bool {
    match e.as_number() {
        Some(n) => n.as_integer().is_some() || !is_rational_lit(e),
        None => crate::assume::facts(e).integer() == Some(true),
    }
}

/// The Bessel functions of the given order at `argument(root)`, where `root`
/// is the square root of `-amplitude`, or of `amplitude` when that is positive
/// (then with the modified functions). The slopes use
/// `J_n' = J_(n-1) - n/z*J_n` and its like; `offset` has to contain the second
/// term, and the argument must have the derivative `root*rise`.
fn bessel(
    c: &Context,
    amplitude: &Expr,
    order: &Expr,
    argument: impl Fn(&Expr) -> Expr,
    rise: &Expr,
    offset: Expr,
) -> Result<Pair> {
    let lower = sub(c, order, &c.one());
    let modified = is_positive(amplitude);
    let root = if modified {
        sqrt(c, amplitude)
    } else {
        sqrt(c, &neg(c, amplitude))
    };
    let z = argument(&root);
    let (first, second) = if modified {
        (Func::Besseli, Func::Besselk)
    } else {
        (Func::Besselj, Func::Bessely)
    };
    let at = |f: Func, n: &Expr| func(c, f, &[n.clone(), z.clone()]);
    let second_slope = at(second, &lower)?;
    Ok(Pair {
        values: [at(first, order)?, at(second, order)?],
        slopes: [
            at(first, &lower)?,
            if modified {
                neg(c, &second_slope)
            } else {
                second_slope
            },
        ],
        scale: m2(c, &root, rise),
        offset,
    })
}

/// `v'' = a*v` for `a = A*x**p + B*x**((p - 2)/2) + C/x**2`. With `entire`, a
/// pair that is analytic at `x = 0` if the equation is.
fn power_family(c: &Context, a: &Expr, x: &Expr, entire: bool) -> Result<Option<Pair>> {
    let Some(mut terms) = power_terms(c, a, x) else {
        return Ok(None);
    };
    let two = int(c, 2);
    let mut inverse_square = c.zero();
    terms.retain(|(f, p)| {
        let square = *p == int(c, -2);
        if square {
            inverse_square = f.clone();
        }
        !square && !f.is_zero()
    });
    if let [(f1, p1), (f0, p0)] = terms.as_slice()
        && inverse_square.is_zero()
    {
        for ((slope, p), (level, q)) in [((f1, p1), (f0, p0)), ((f0, p0), (f1, p1))] {
            if p.is_one() && q.is_zero() {
                return airy(c, slope, level, x).map(Some);
            }
        }
    }
    if let [(slope, p)] = terms.as_slice()
        && p.is_one()
        && inverse_square.is_zero()
    {
        return airy(c, slope, &c.zero(), x).map(Some);
    }
    let related = |p: &Expr, q: &Expr| -> Result<bool> {
        Ok(expand(
            c,
            &add(c, vec![p.clone(), neg(c, &two), m2(c, &int(c, -2), q)]),
        )?
        .is_zero())
    };
    let (amplitude, power, middle) = match terms.as_slice() {
        [(f, p)] => (f.clone(), p.clone(), c.zero()),
        [(f, p), (g, q)] if related(p, q)? => (f.clone(), p.clone(), g.clone()),
        [(g, q), (f, p)] if related(p, q)? => (f.clone(), p.clone(), g.clone()),
        _ => return Ok(None),
    };
    let k = div(c, &a2(c, &power, &two), &two);
    if k.is_zero() {
        return Ok(None);
    }
    let half = rat(c, 1, 2);
    let s = sqrt(c, &a2(c, &inverse_square, &rat(c, 1, 4)));
    let ratio = cancel(c, &div(c, &s, &k))?;
    let raised = pow(c, x, &k);
    let lowered = pow(c, x, &sub(c, &k, &c.one()));
    if middle.is_zero() {
        let regular = inverse_square.is_zero()
            && crate::assume::facts(&power).nonnegative() == Some(true)
            && crate::assume::facts(&power).integer() == Some(true);
        if !(entire && regular) {
            return bessel(
                c,
                &amplitude,
                &ratio,
                |root| div(c, &m2(c, root, &raised), &k),
                &lowered,
                div(c, &sub(c, &half, &s), x),
            )
            .map(Some);
        }
        let z = div(
            c,
            &m2(c, &amplitude, &powi(c, &raised, 2)),
            &m2(c, &int(c, 4), &powi(c, &k, 2)),
        );
        let even = hypergeometric(c, &[], sub(c, &c.one(), &ratio), &z)?;
        let odd = m2(c, x, &hypergeometric(c, &[], a2(c, &c.one(), &ratio), &z)?);
        return differentiated(c, x, [odd, even], c.zero()).map(Some);
    }
    if may_be_integer(&m2(c, &two, &ratio)) {
        return Ok(None);
    }
    let root = sqrt(c, &amplitude);
    let z = div(c, &mul(c, vec![two.clone(), root.clone(), raised]), &k);
    let shift = div(c, &middle, &mul(c, vec![two.clone(), k, root.clone()]));
    let values = confluent(c, &ratio, &shift, &z)?;
    let [plus, minus] = values;
    Ok(Some(differentiated(
        c,
        x,
        [
            m2(c, &pow(c, x, &a2(c, &half, &s)), &plus),
            m2(c, &pow(c, x, &sub(c, &half, &s)), &minus),
        ],
        neg(c, &m2(c, &root, &lowered)),
    )?))
}

/// The confluent factors `1F1(1/2 ± m + shift; 1 ± 2*m; z)`.
fn confluent(c: &Context, m: &Expr, shift: &Expr, z: &Expr) -> Result<[Expr; 2]> {
    let one = |m: &Expr| -> Result<Expr> {
        let upper = add(c, vec![rat(c, 1, 2), m.clone(), shift.clone()]);
        let lower = a2(c, &c.one(), &m2(c, &int(c, 2), m));
        hypergeometric(c, &[upper], lower, z)
    };
    Ok([one(m)?, one(&neg(c, m))?])
}

fn differentiated(c: &Context, x: &Expr, values: [Expr; 2], offset: Expr) -> Result<Pair> {
    let slopes = [diff(c, &values[0], x)?, diff(c, &values[1], x)?];
    Ok(Pair {
        values,
        slopes,
        scale: c.one(),
        offset,
    })
}

/// `v'' = (slope*x + level)*v`.
fn airy(c: &Context, slope: &Expr, level: &Expr, x: &Expr) -> Result<Pair> {
    let third = rat(c, 1, 3);
    let root = if crate::assume::facts(slope).negative() == Some(true) {
        neg(c, &pow(c, &neg(c, slope), &third))
    } else {
        pow(c, slope, &third)
    };
    let z = a2(c, &m2(c, &root, x), &div(c, level, &powi(c, &root, 2)));
    Ok(Pair {
        values: [f1(c, Func::Airyai, &z)?, f1(c, Func::Airybi, &z)?],
        slopes: [f1(c, Func::Airyaiprime, &z)?, f1(c, Func::Airybiprime, &z)?],
        scale: root,
        offset: c.zero(),
    })
}

/// `v'' = a*v` for `a = A*exp(2*r*x) + B*exp(r*x) + C`.
fn exponential_family(c: &Context, a: &Expr, x: &Expr) -> Result<Option<Pair>> {
    let Some(mut terms) = exponential_terms(c, a, x)? else {
        return Ok(None);
    };
    let mut level = c.zero();
    terms.retain(|(f, r)| {
        if r.is_zero() {
            level = f.clone();
        }
        !r.is_zero() && !f.is_zero()
    });
    let two = int(c, 2);
    let s = sqrt(c, &level);
    match terms.as_slice() {
        [(amplitude, rate)] => {
            let half_rate = div(c, rate, &two);
            let rise = exp(c, &m2(c, &half_rate, x))?;
            bessel(
                c,
                amplitude,
                &div(c, &s, &half_rate),
                |root| div(c, &m2(c, root, &rise), &half_rate),
                &rise,
                neg(c, &s),
            )
            .map(Some)
        }
        [(f, p), (g, q)] => {
            let (amplitude, middle, rate) = if sub(c, p, &m2(c, &two, q)).is_zero() {
                (f, g, q)
            } else if sub(c, q, &m2(c, &two, p)).is_zero() {
                (g, f, p)
            } else {
                return Ok(None);
            };
            let ratio = div(c, &s, rate);
            if may_be_integer(&m2(c, &two, &ratio)) {
                return Ok(None);
            }
            let root = sqrt(c, amplitude);
            let rise = exp(c, &m2(c, rate, x))?;
            let z = div(
                c,
                &mul(c, vec![two.clone(), root.clone(), rise.clone()]),
                rate,
            );
            let shift = div(c, middle, &mul(c, vec![two, rate.clone(), root.clone()]));
            let [plus, minus] = confluent(c, &ratio, &shift, &z)?;
            let growth = m2(c, &s, x);
            Ok(Some(differentiated(
                c,
                x,
                [
                    m2(c, &exp(c, &growth)?, &plus),
                    m2(c, &exp(c, &neg(c, &growth))?, &minus),
                ],
                neg(c, &m2(c, &root, &rise)),
            )?))
        }
        _ => Ok(None),
    }
}

/// The points that may be the centre of a [`power_family`]: the axis of a
/// parabola, or the only pole.
fn centres(c: &Context, a: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    let mut out = vec![c.zero()];
    let (_, den) = numer_denom(c, &together(c, a)?);
    if has_free(c, &den, x) {
        let roots = solve_list(c, &den, x, crate::solve::SolveFlags::default());
        if let Ok([pole]) = roots.as_deref()
            && !has(pole, x)
        {
            out.push(pole.clone());
        }
    } else if let Some(terms) = power_terms(c, a, x) {
        let of = |n: i64| {
            terms
                .iter()
                .find(|(_, p)| *p == int(c, n))
                .map(|(f, _)| f.clone())
        };
        if let (Some(square), Some(linear)) = (of(2), of(1)) {
            out.push(neg(c, &div(c, &linear, &m2(c, &int(c, 2), &square))));
        }
    }
    Ok(out)
}

/// Two solutions of `v'' = a*v` from the solvers of linear equations.
fn from_linear_solvers(c: &Context, a: &Expr, x: &Expr) -> Result<Option<Pair>> {
    let unknown = crate::function::FunctionHead::undefined("v", &[])?;
    let v = apply(c, &unknown, std::slice::from_ref(x))?;
    let equation = sub(c, &diffn(c, &v, x, 2)?, &m2(c, a, &v));
    let DsolveOut::Sols(found) = dsolve(c, &equation, Some(&v), true, &OdeOpts::default())? else {
        return Ok(None);
    };
    let [solution] = found.as_slice() else {
        return Ok(None);
    };
    let right = rhs(solution);
    if lhs(solution) != v || has_order(&right) || has_integral(&right) || has(&right, &v) {
        return Ok(None);
    }
    let known = free(c, &equation);
    let mut constants: Vec<Expr> = free(c, &right)
        .into_iter()
        .filter(|s| !known.contains(s))
        .collect();
    crate::order::ordered(&mut constants);
    let [first, second] = constants.as_slice() else {
        return Ok(None);
    };
    let basis = |on: &Expr, off: &Expr| -> Result<Expr> {
        subs_dict(c, &right, &[(on.clone(), c.one()), (off.clone(), c.zero())])
    };
    let values = [basis(first, second)?, basis(second, first)?];
    if values.iter().any(|v| v.is_zero() || has_infinity(v)) {
        return Ok(None);
    }
    differentiated(c, x, values, c.zero()).map(Some)
}

fn linear_pair(c: &Context, a: &Expr, x: &Expr, entire: bool) -> Result<Option<Pair>> {
    for centre in centres(c, a, x)? {
        let moved = if centre.is_zero() {
            a.clone()
        } else {
            let moved = subs(c, a, x, &a2(c, x, &centre))?;
            expand(c, &cancel(c, &moved)?)?
        };
        if let Some(pair) = power_family(c, &moved, x, entire)? {
            return pair.shifted(c, x, &centre).map(Some);
        }
    }
    if let Some(pair) = exponential_family(c, a, x)? {
        return Ok(Some(pair));
    }
    if c.is_expr_kind(
        a,
        std::slice::from_ref(x),
        crate::build::predicates::ExprKind::RationalFunction,
    ) == Some(true)
    {
        return from_linear_solvers(c, a, x);
    }
    Ok(None)
}

/// The solution of a Riccati equation through its linear equation: the
/// general one, or the one with the given value at a point. `None` when the
/// equation is no Riccati equation or the linear one is not solved.
pub fn solve(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    conditions: &[(Expr, Expr)],
) -> Result<Option<Expr>> {
    let [x] = func.args() else { return Ok(None) };
    let anchor = match conditions {
        [] => None,
        [(at, value)]
            if is_applied_undef(at)
                && head(at) == head(func)
                && at.args().len() == 1
                && !has(value, x) =>
        {
            Some((at.args()[0].clone(), value.clone()))
        }
        _ => return Ok(None),
    };
    let p = OdeProblem::new(c, equation, func, x, false);
    if !is_symbol(x) || p.order() != 1 {
        return Ok(None);
    }
    let Some(b) = coefficients(&p)? else {
        return Ok(None);
    };
    let [b0, b1, b2] = &b;
    let a = expand(c, &cancel(c, &normal_a(c, x, b0, b1, b2)?)?)?;
    let Some(pair) = linear_pair(c, &a, x, anchor.is_some())? else {
        return Ok(None);
    };
    let shift = div(c, &a2(c, b1, &div(c, &diff(c, b2, x)?, b2)), &int(c, 2));
    let rest = expand(c, &cancel(c, &a2(c, &pair.offset, &shift))?)?;
    let (slope, value, check) = match anchor {
        None => {
            let constant = &p.numbered_constants(1)[0];
            let mix = |v: &[Expr; 2]| a2(c, &m2(c, constant, &v[0]), &v[1]);
            (
                mix(&pair.slopes),
                mix(&pair.values),
                vec![(constant.clone(), rat(c, 3, 7))],
            )
        }
        Some((point, wanted)) => {
            let at = |e: &Expr| subs(c, e, x, &point);
            let wanted = neg(c, &a2(c, &m2(c, &at(b2)?, &wanted), &at(&rest)?));
            let mut miss = vec![];
            for i in 0..2 {
                let e = sub(
                    c,
                    &m2(c, &at(&pair.scale)?, &at(&pair.slopes[i])?),
                    &m2(c, &wanted, &at(&pair.values[i])?),
                );
                if has_infinity(&e) {
                    return Ok(None);
                }
                miss.push(simplify(c, &e)?);
            }
            // miss[0]*C1 + miss[1]*C2 = 0
            let weights = if miss[1].is_zero() {
                [c.zero(), c.one()]
            } else if miss[0].is_zero() {
                [c.one(), c.zero()]
            } else {
                if miss
                    .iter()
                    .any(|e| numeric(c, e, &[]).is_some_and(|z| z.norm() < 1e-9))
                {
                    return Ok(None);
                }
                [c.one(), neg(c, &simplify(c, &div(c, &miss[0], &miss[1]))?)]
            };
            let mix = |v: &[Expr; 2]| a2(c, &m2(c, &weights[0], &v[0]), &m2(c, &weights[1], &v[1]));
            (mix(&pair.slopes), mix(&pair.values), vec![])
        }
    };
    let ratio = mul(c, vec![pair.scale.clone(), slope, powi(c, &value, -1)]);
    let answer = neg(c, &div(c, &a2(c, &ratio, &rest), b2));
    if !confirmed(c, x, &b, &answer, check)? {
        return Ok(None);
    }
    Ok(Some(eq(c, func, &answer)?))
}

pub(in crate::ode) fn numeric(
    c: &Context,
    e: &Expr,
    at: &[(Expr, Expr)],
) -> Option<num_complex::Complex64> {
    let e = xreplace(e, at).ok()?;
    let z = crate::numeric::complex_value_evalf_bounded(c, &e, 64);
    let failed = crate::build::take_pending_error().is_some();
    z.filter(|z| !failed && z.re.is_finite() && z.im.is_finite())
}

/// Values for the symbols of `of` but `x`, as their assumptions allow.
pub(in crate::ode) fn sample_values<'a>(
    c: &Context,
    x: &Expr,
    of: impl IntoIterator<Item = &'a Expr>,
    at: &mut Vec<(Expr, Expr)>,
) {
    let mut others: Vec<Expr> = of
        .into_iter()
        .flat_map(|e| free(c, e))
        .filter(|s| s != x && !at.iter().any(|(k, _)| k == s))
        .collect();
    crate::order::ordered(&mut others);
    others.dedup();
    for (i, s) in others.iter().enumerate() {
        let known = crate::assume::facts(s);
        let n = i as i64;
        let value = if known.integer() == Some(true) {
            int(c, 2 + n)
        } else {
            rat(c, 5 + 2 * n, 4)
        };
        let negative = known.negative() == Some(true) || known.nonpositive() == Some(true);
        at.push((s.clone(), if negative { neg(c, &value) } else { value }));
    }
}

/// Whether the answer satisfies the equation at every point where it has a
/// value, and at one at least.
fn confirmed(
    c: &Context,
    x: &Expr,
    [b0, b1, b2]: &[Expr; 3],
    answer: &Expr,
    mut at: Vec<(Expr, Expr)>,
) -> Result<bool> {
    let slope = diff(c, answer, x)?;
    sample_values(c, x, [answer, b0, b1, b2], &mut at);
    let mut good = 0;
    for point in [(3, 10), (7, 5), (-4, 5)] {
        let mut there = at.clone();
        there.push((x.clone(), rat(c, point.0, point.1)));
        let value = |e: &Expr| numeric(c, e, &there);
        let (Some(f), Some(df), Some(b0), Some(b1), Some(b2)) = (
            value(answer),
            value(&slope),
            value(b0),
            value(b1),
            value(b2),
        ) else {
            continue;
        };
        let parts = [b0, b1 * f, b2 * f * f];
        let size = parts.iter().map(|z| z.norm()).sum::<f64>().max(1.0);
        if (df - parts[0] - parts[1] - parts[2]).norm() > 1e-6 * size {
            return Ok(false);
        }
        good += 1;
    }
    Ok(good > 0)
}

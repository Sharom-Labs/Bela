//! Put a solution into its equation at several points, with concrete
//! functions for the arbitrary ones.

use bela_core::hash::ExprMap;
use bela_core::{Compound, Context, Expr, Func, Result};
use bela_eval::Complex64;
use bela_ode::ode::util::*;

use crate::exact::{cancels, is_zero};
use crate::numbers::Values;
use crate::problem::Problem;

/// A solution: the function itself, or the two sides of a relation it
/// satisfies, in the variables and [`Problem::value`].
#[derive(Clone, Debug)]
pub enum Candidate {
    Explicit(Expr),
    Implicit(Expr, Expr),
}

/// Values of the parameters, taken in turn; the second round has negative ones.
const PARAMETERS: [[f64; 7]; 2] = [
    [1.3, 0.7, 0.45, 1.15, 1.5, 0.85, 2.1],
    [-0.6, 1.7, 0.35, -1.25, 0.55, 2.3, -0.8],
];
/// Values of the constants in an answer, another one at each point.
const CONSTANTS: [f64; 13] = [
    0.43, -0.6, 3.7, 0.04, -5.2, 1.3, -0.05, 11.0, -1.4, 0.8, 2.2, -0.25, -13.0,
];
/// Coordinates of the points; each point takes them from another start.
const COORDINATES: [f64; 11] = [
    0.83, 0.37, 1.31, 0.59, 1.07, 0.46, 0.71, 1.43, 0.94, 0.52, 1.19,
];
const POINTS: usize = 14;
/// So many points lie where all variables are positive.
const POSITIVE: usize = 5;
const ENOUGH: usize = 3;
const TOLERANCE: f64 = 1e-7;
/// Terms this large leave nothing of a small sum: a point shows no more than
/// that an answer fails, by [`COARSE`] of the terms.
const LARGE: f64 = 1e9;
const COARSE: f64 = 1e-4;

/// Whether the candidate holds: where the points do not decide, all its terms
/// have to cancel. At each point where the equation has a value,
/// with its roots as they are, for constants and arbitrary functions of
/// either sign. An answer for a part of these only is none.
pub fn holds(c: &Context, problem: &Problem, candidate: &Candidate) -> Result<bool> {
    Ok(verdict(c, problem, candidate)? == Verdict::Holds)
}

/// What the points say about an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Holds,
    Fails,
    /// Too few points where the equation has a value.
    Unknown,
}

pub fn verdict(c: &Context, problem: &Problem, candidate: &Candidate) -> Result<Verdict> {
    // Values of integrals take long, and there are none across a pole.
    if let Candidate::Explicit(u) = candidate
        && has_integral(u)
        && cancels(c, problem, u)?
    {
        return Ok(Verdict::Holds);
    }
    let known = applied_undefs(&problem.equation);
    let arbitrary = match candidate {
        Candidate::Explicit(e) => applied_undefs(e),
        Candidate::Implicit(l, r) => applied_undefs(&sub(c, l, r)),
    };
    let samples = if arbitrary.iter().all(|f| known.contains(f)) {
        &[Sample::Plain][..]
    } else {
        &[Sample::Plain, Sample::Negative]
    };
    let mut out = Verdict::Holds;
    for sample in samples {
        match count(c, problem, candidate, *sample)? {
            Some(points) if points.bad > 0 => return Ok(Verdict::Fails),
            Some(points) if points.good >= ENOUGH => {}
            Some(points) if points.far_off >= ENOUGH => return Ok(Verdict::Fails),
            _ => out = Verdict::Unknown,
        }
    }
    if out == Verdict::Unknown && has_no_value(c, candidate)? {
        out = Verdict::Fails;
    }
    if out == Verdict::Unknown
        && let Candidate::Explicit(u) = candidate
        && !has_integral(u)
        && cancels(c, problem, u)?
    {
        out = Verdict::Holds;
    }
    Ok(out)
}

/// Whether numbers for the symbols leave `nan` or `zoo` in the answer, each
/// time. That is no solution; an answer that only this check cannot evaluate
/// is another matter.
fn has_no_value(c: &Context, candidate: &Candidate) -> Result<bool> {
    let e = match candidate {
        Candidate::Explicit(e) => e.clone(),
        Candidate::Implicit(l, r) => sub(c, l, r),
    };
    if !has_undefined(&e) {
        return Ok(false);
    }
    let mut symbols: Vec<Expr> = c.free_symbols(&e).into_iter().collect();
    bela_core::order::ordered(&mut symbols);
    for k in 0..ENOUGH {
        let at: Vec<(Expr, Expr)> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let x = COORDINATES[(k * 3 + i * 4) % COORDINATES.len()];
                let x = value_of(s, if (k >> (i % 2)) & 1 == 1 { -x } else { x });
                (s.clone(), rat(c, (x * 100.0).round() as i64, 100))
            })
            .collect();
        let Ok(value) = c.subs_dict(&e, &at) else {
            // A function that does not take such a number.
            let _ = bela_core::take_pending_error();
            bela_core::interrupt::check_work()?;
            return Ok(false);
        };
        if !has_undefined(&value) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn has_undefined(e: &Expr) -> bool {
    let c = e.context();
    let (nan, zoo) = (c.nan(), c.zoo());
    has(e, &nan) || has(e, &zoo)
}

/// Which concrete functions stand for the arbitrary ones that are not in the
/// equation.
#[derive(Clone, Copy, PartialEq)]
enum Sample {
    Plain,
    Negative,
}

/// Whether an expression meets initial data: at points of either sign where
/// the data are real numbers, or because all terms cancel.
pub fn agrees(c: &Context, e: &Expr, data: &Expr) -> Result<bool> {
    let rest = sub(c, e, data);
    // Values of integrals take long.
    if has_integral(&rest) {
        return Ok(is_zero(c, &rest)? || agrees_at_points(c, e, data)?);
    }
    Ok(rest.is_zero() || agrees_at_points(c, e, data)? || is_zero(c, &rest)?)
}

fn agrees_at_points(c: &Context, e: &Expr, data: &Expr) -> Result<bool> {
    let (e, data) = (concrete(c, e)?, concrete(c, data)?);
    let mut symbols: Vec<Expr> = free(c, &tuple(c, vec![e.clone(), data.clone()]))
        .into_iter()
        .collect();
    bela_core::order::ordered(&mut symbols);
    let (Some(e), Some(data)) = (
        Values::compile(c, &symbols, &[e])?,
        Values::compile(c, &symbols, &[data])?,
    ) else {
        return Ok(false);
    };
    let (mut good, mut missing) = (0, 0);
    for k in 0..POINTS {
        let at: Vec<Complex64> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| Complex64::new(value_of(s, coordinate(k, i)), 0.0))
            .collect();
        let Some(right) = data.at(&at).filter(|z| z[0].im == 0.0) else {
            continue;
        };
        let Some(left) = e.at(&at) else {
            missing += 1;
            continue;
        };
        if (left[0] - right[0]).norm() > TOLERANCE * right[0].norm().max(1.0) {
            return Ok(false);
        }
        good += 1;
    }
    Ok(good >= ENOUGH && good > missing)
}

/// Coordinate `i` of point `k`: the first points are positive, the others
/// have signs in turn.
fn coordinate(k: usize, i: usize) -> f64 {
    let x = COORDINATES[(k * 3 + i * 4 + k / 4) % COORDINATES.len()];
    let down = k >= POSITIVE && (k - POSITIVE + 1) >> (i % 3) & 1 == 1;
    if down { -x } else { x }
}

/// Whether the expression is zero at the points, with the symbols' values.
pub fn vanishes(c: &Context, e: &Expr) -> Result<bool> {
    let e = concrete(c, e)?;
    let mut symbols: Vec<Expr> = free(c, &e).into_iter().collect();
    bela_core::order::ordered(&mut symbols);
    let Some(program) = Values::compile(c, &symbols, &c.make_add_args(&e))? else {
        return Ok(false);
    };
    let mut good = 0;
    for k in 0..POINTS {
        let at: Vec<Complex64> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let x = COORDINATES[(k * 3 + i * 4 + k / 4) % COORDINATES.len()];
                Complex64::new(value_of(s, x), 0.0)
            })
            .collect();
        let Some(parts) = program.at(&at) else {
            continue;
        };
        let size: f64 = parts.iter().map(|z| z.norm()).sum();
        if parts.iter().sum::<Complex64>().norm() > TOLERANCE * size.max(1.0) {
            return Ok(false);
        }
        good += 1;
    }
    Ok(good >= ENOUGH)
}

/// The numbers of points where the candidate holds and where it does not.
#[derive(Default)]
struct Points {
    good: usize,
    bad: usize,
    /// It does not, by far, where the terms are [`LARGE`].
    far_off: usize,
}

/// `None` when the candidate has no numerical value.
fn count(
    c: &Context,
    problem: &Problem,
    candidate: &Candidate,
    sample: Sample,
) -> Result<Option<Points>> {
    let known: Vec<String> = applied_undefs(&problem.equation)
        .iter()
        .filter_map(head)
        .map(|h| h.name().to_string())
        .collect();
    let concrete = |c: &Context, e: &Expr| concrete_with(c, e, sample, &known);
    let form = concrete(c, &problem.form)?;
    let (mut inputs, jets) = match candidate {
        Candidate::Explicit(u) => {
            let u = concrete(c, u)?;
            let mut jets = vec![u.clone()];
            for (by, _) in &problem.derivatives {
                let mut d = u.clone();
                for v in by {
                    d = diff(c, &d, v)?;
                }
                jets.push(d);
            }
            (problem.variables.clone(), jets)
        }
        Candidate::Implicit(left, right) => {
            let relation = concrete(c, &sub(c, left, right))?;
            let slope = diff(c, &relation, &problem.value)?;
            let mut jets = vec![problem.value.clone()];
            for (by, _) in &problem.derivatives {
                let [v] = by.as_slice() else {
                    return Ok(None);
                };
                jets.push(neg(c, &div(c, &diff(c, &relation, v)?, &slope)));
            }
            let mut inputs = problem.variables.clone();
            inputs.push(problem.value.clone());
            (inputs, jets)
        }
    };
    let own = inputs.len();
    let mut names = vec![problem.value.clone()];
    names.extend(problem.derivatives.iter().map(|(_, name)| name.clone()));
    let mut parameters = bela_core::hash::ExprSet::default();
    for e in jets.iter().chain([&form]) {
        parameters.extend(free(c, e));
    }
    let mut parameters: Vec<Expr> = parameters
        .into_iter()
        .filter(|p| !inputs.contains(p) && !names.contains(p))
        .collect();
    bela_core::order::ordered(&mut parameters);
    inputs.extend(parameters.iter().cloned());
    let mut form_inputs = problem.variables.clone();
    form_inputs.extend(parameters.iter().cloned());
    form_inputs.extend(names);
    let Some(jets) = Values::compile(c, &inputs, &jets)? else {
        return Ok(None);
    };
    let Some(terms) = Values::compile(c, &form_inputs, &c.make_add_args(&form))? else {
        return Ok(None);
    };
    let given = c.free_symbols(&problem.equation);
    let n = problem.variables.len();
    let mut points = Points::default();
    for round in PARAMETERS {
        for k in 0..POINTS {
            let mut at: Vec<Complex64> = (0..own)
                .map(|i| Complex64::new(value_of(&inputs[i], coordinate(k, i)), 0.0))
                .collect();
            at.extend(parameters.iter().enumerate().map(|(i, p)| {
                let x = if given.contains(p) {
                    round[i % round.len()] + 0.17 * (i / round.len()) as f64
                } else {
                    CONSTANTS[(k * (2 * i + 1) + i) % CONSTANTS.len()]
                };
                Complex64::new(value_of(p, x), 0.0)
            }));
            let Some(values) = jets.at(&at) else {
                continue;
            };
            let mut form_at: Vec<Complex64> = at[..n].to_vec();
            form_at.extend(&at[own..]);
            form_at.extend(&values);
            let Some(parts) = terms.at(&form_at) else {
                continue;
            };
            let size: f64 = parts.iter().map(|z| z.norm()).sum();
            let rest = parts.iter().sum::<Complex64>().norm();
            if size > LARGE {
                points.far_off += usize::from(rest > COARSE * size);
            } else if rest <= TOLERANCE * size.max(1.0) {
                points.good += 1;
            } else {
                points.bad += 1;
            }
        }
        if points.bad > POINTS / 2 {
            break;
        }
    }
    Ok(Some(points))
}

/// `x`, or a value near it that the assumptions on `symbol` allow.
fn value_of(symbol: &Expr, x: f64) -> f64 {
    let known = bela_core::assume::facts(symbol);
    let x = if known.extended_nonnegative() == Some(true) {
        x.abs()
    } else if known.extended_nonpositive() == Some(true) {
        -x.abs()
    } else {
        x
    };
    if known.integer() == Some(true) {
        let up = (2.0 * x).round();
        if up == 0.0 { 1.0 } else { up }
    } else {
        x
    }
}

/// The expression with a concrete function for each arbitrary one and a
/// lower limit for each integral without one.
pub(crate) fn concrete(c: &Context, e: &Expr) -> Result<Expr> {
    concrete_with(c, e, Sample::Plain, &[])
}

fn concrete_with(c: &Context, e: &Expr, sample: Sample, known: &[String]) -> Result<Expr> {
    let mut e = e.clone();
    // An argument can hold another function: from the inside out.
    for _ in 0..8 {
        let mut inner = applied_undefs(&e);
        inner.retain(|f| f.args().iter().all(|a| applied_undefs(a).is_empty()));
        if inner.is_empty() {
            break;
        }
        let mut names = ExprMap::default();
        for call in inner {
            let mut value = sample_function(c, &call)?;
            let own = head(&call).is_none_or(|h| known.iter().any(|k| *k == h.name()));
            if sample == Sample::Negative && !own {
                value = sub(c, &rat(c, -9, 4), &value);
            }
            names.insert(call, value);
        }
        e = c.xreplace_one(&e, &names);
        if !derivatives(&e).is_empty() || has_where(&e, |n| is_kind(n, Compound::Subs)) {
            e = doit(c, &e)?;
        }
    }
    lower_limits(c, &e)
}

/// A smooth function, positive near the points, that depends on the name.
fn sample_function(c: &Context, call: &Expr) -> Result<Expr> {
    let name = head(call).map(|h| h.name().to_string()).unwrap_or_default();
    let seed = name.bytes().fold(7i64, |s, b| (s * 31 + i64::from(b)) % 97);
    let args = call.args();
    let constant = rat(c, 150 + seed, 100);
    let Some(first) = args.first() else {
        return Ok(constant);
    };
    let mut terms = vec![
        constant,
        div(c, &f1(c, Func::Sin, first)?, &int(c, 3)),
        div(c, &powi(c, first, 2), &int(c, 7 + seed % 5)),
    ];
    for (i, z) in args.iter().enumerate().skip(1) {
        let i = i as i64;
        terms.push(div(c, &f1(c, Func::Cos, z)?, &int(c, 1 + i)));
        terms.push(div(c, &m2(c, first, z), &int(c, 5 + i)));
        terms.push(div(c, &powi(c, z, 2), &int(c, 11)));
    }
    Ok(add(c, terms))
}

/// `Integral(f, x)` and `Integral(f, (s, x))` from a fixed point.
fn lower_limits(c: &Context, e: &Expr) -> Result<Expr> {
    if !has_integral(e) {
        return Ok(e.clone());
    }
    let args = e
        .args()
        .iter()
        .map(|a| lower_limits(c, a))
        .collect::<Result<Vec<_>>>()?;
    if !is_integral(e) {
        return c.rebuild(e.node(), args);
    }
    let start = rat(c, 3, 10);
    let mut body = args[0].clone();
    for limit in &args[1..] {
        let limit = limit.args();
        body = match limit {
            [x] => {
                let s = dummy(c, "s");
                integral_lim(c, &subs(c, &body, x, &s)?, &s, Some(&start), Some(x))?
            }
            [s, x] => integral_lim(c, &body, s, Some(&start), Some(x))?,
            [s, a, b] => integral_lim(c, &body, s, Some(a), Some(b))?,
            _ => return not_impl("an integral of this form"),
        };
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `Piecewise((arm, condition), (nan, True))` has no value.
    fn is_empty(arm: &str, condition: &str) -> bool {
        bela_engine::install_all();
        let c = Context::new();
        let text = format!("Piecewise(({arm}, {condition}), (nan, True))");
        let e = bela_parsing::sympy::parse_expr(&c, &text)
            .unwrap_or_else(|_| panic!("cannot read {text}"));
        has_no_value(&c, &Candidate::Explicit(e)).expect("a decision")
    }

    #[test]
    fn nan_counts_where_it_is_the_arm_that_applies() {
        assert!(is_empty("x*y", "Eq(a, 0)"));
        assert!(!is_empty("x*y", "Ne(a, 0)"));
        // The check has no value for these arms, but they are not nan.
        assert!(!is_empty("totient(x)", "Ne(a, 0)"));
        assert!(!is_empty("f(x)", "Ne(a, 0)"));
    }
}

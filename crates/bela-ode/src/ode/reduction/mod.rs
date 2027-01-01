//! Nonlinear equations of the second order that a group reduces to the first
//! (S. Lie; P. J. Olver, Applications of Lie Groups to Differential Equations,
//! 1993, 2.5):
//!
//! - without `x`: `p(y) = y'` satisfies `p*p' = y''(y, p)`;
//! - without `y`: `y'` satisfies an equation of the first order;
//! - homogeneous in `y`: `y = exp(Integral(z))`;
//! - with a scaling `x -> k*x`, `y -> k**n*y`: `y = x**n*v(log(x))`, and the
//!   equation of `v` is without `log(x)`;
//! - exact: a derivative of an equation of the first order.
//!
//! The first integral is put into the equation before it is used.
#[allow(unused_imports)]
use crate::prelude::*;

mod exact;
mod motion;
pub(super) mod scaling;
#[cfg(test)]
mod tests;

use super::problem::OdeProblem;
use super::riccati::linearization::{numeric, sample_values};
use super::single::Matched;
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr, Func};
use crate::function::FunctionHead;
pub(super) use motion::Start;
use scaling::Scaling;

pub(super) const HINT: &str = "2nd_nonlinear_reducible";

/// The work for all reductions together.
const WHOLE: u64 = 5_000_000;
/// The work for the equation of the first order.
const FIRST_ORDER: u64 = 1_500_000;
/// The work to solve a relation for the function.
pub(super) const INVERSION: u64 = 500_000;
/// An integrand with more operations is left as it is, and no equation of the
/// first order with more is tried.
const LARGE: i64 = 300;
/// The work for one integral.
const INTEGRAL: u64 = 700_000;

/// `e(x, y, y', y'') = 0`, with symbols for the four.
#[derive(Clone)]
pub(super) struct Jet {
    pub e: Expr,
    pub x: Expr,
    pub y: Expr,
    pub p: Expr,
    pub q: Expr,
}

impl Jet {
    fn new(c: &Context, e: &Expr, x: Expr) -> Jet {
        Jet {
            e: e.clone(),
            x,
            y: dummy(c, "y"),
            p: dummy(c, "p"),
            q: dummy(c, "q"),
        }
    }

    fn of(c: &Context, equation: &Expr, func: &Expr) -> Result<Option<Jet>> {
        let x = &func.args()[0];
        if !is_symbol(x) || func.args().len() != 1 {
            return Ok(None);
        }
        let mut j = Jet::new(c, equation, x.clone());
        let whole = if is_eq(equation) {
            sub(c, &lhs(equation), &rhs(equation))
        } else {
            equation.clone()
        };
        let pairs = [
            (diffn(c, func, x, 2)?, j.q.clone()),
            (diffn(c, func, x, 1)?, j.p.clone()),
            (func.clone(), j.y.clone()),
        ];
        let e = xreplace(&whole, &pairs)?;
        let other = |e: &Expr| {
            is_applied_undef(e)
                || is_derivative(e)
                || is_integral(e)
                || is_kind(e, crate::expr::Compound::Subs)
        };
        if has_where(&e, other) || !has(&e, &j.q) {
            return Ok(None);
        }
        j.e = numer_denom(c, &together(c, &e)?).0;
        Ok(has(&j.e, &j.q).then_some(j))
    }

    /// The same for an equation of the first order, without `q`.
    pub fn first_order(c: &Context, equation: &Expr, func: &Expr) -> Result<Option<Jet>> {
        let x = &func.args()[0];
        if !is_symbol(x) || func.args().len() != 1 {
            return Ok(None);
        }
        let mut j = Jet::new(c, equation, x.clone());
        let whole = if is_eq(equation) {
            sub(c, &lhs(equation), &rhs(equation))
        } else {
            equation.clone()
        };
        let pairs = [
            (diffn(c, func, x, 1)?, j.p.clone()),
            (func.clone(), j.y.clone()),
        ];
        let e = xreplace(&whole, &pairs)?;
        // One with cases can have other symmetries in each, and a solution of one
        // of them is none of the equation.
        let has_cases = |e: &Expr| {
            use Func::{Ceiling, DiracDelta, Floor, Heaviside};
            is_func(e, Func::Piecewise)
                || [Ceiling, DiracDelta, Floor, Heaviside]
                    .iter()
                    .any(|&f| is_func(e, f))
        };
        if has_where(&e, |e| {
            is_applied_undef(e) || is_derivative(e) || is_integral(e) || has_cases(e)
        }) {
            return Ok(None);
        }
        j.e = numer_denom(c, &together(c, &e)?).0;
        Ok(has(&j.e, &j.p).then_some(j))
    }

    fn variables(&self) -> [&Expr; 4] {
        [&self.x, &self.y, &self.p, &self.q]
    }

    /// The equation at other values of `y`, `y'`, and `y''`.
    fn at(&self, y: &Expr, p: &Expr, q: &Expr) -> Result<Expr> {
        let pairs = [
            (self.y.clone(), y.clone()),
            (self.p.clone(), p.clone()),
            (self.q.clone(), q.clone()),
        ];
        xreplace(&self.e, &pairs)
    }

    fn is_linear(&self, c: &Context) -> Result<bool> {
        let all = [&self.y, &self.p, &self.q];
        for a in all {
            let slope = diff(c, &self.e, a)?;
            if all.iter().any(|b| has(&slope, b))
                && !all
                    .iter()
                    .all(|b| diff(c, &slope, b).is_ok_and(|e| is_zero(c, &e)))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `y''` as functions of the others.
    fn accelerations(&self, c: &Context) -> Result<Vec<Expr>> {
        let by = diff(c, &self.e, &self.q)?;
        if !has(&expand(c, &by)?, &self.q) {
            let rest = subs(c, &self.e, &self.q, &c.zero())?;
            return Ok(vec![neg(c, &tidy(c, &div(c, &rest, &by)))]);
        }
        let flags = crate::solve::SolveFlags {
            check: false,
            any_branch: true,
            ..Default::default()
        };
        let mut found = solve_for(c, &self.e, &self.q, flags)?;
        found.retain(|e| !has(e, &self.q));
        Ok(if found.len() > 4 { vec![] } else { found })
    }
}

fn is_zero(c: &Context, e: &Expr) -> bool {
    e.is_zero() || expand(c, e).is_ok_and(|e| e.is_zero())
}

pub(super) fn tidy(c: &Context, e: &Expr) -> Expr {
    let found = cancel(c, e);
    let _ = crate::build::take_pending_error();
    found.unwrap_or_else(|_| e.clone())
}

fn unknown(c: &Context, name: &str, of: &Expr) -> Result<Expr> {
    let name = sstr(&dummy(c, name));
    c.apply(
        &FunctionHead::undefined(&name, &[])?,
        std::slice::from_ref(of),
    )
}

/// `f` within the limit; an error of a method means that it found nothing.
pub(super) fn attempt<T>(limit: u64, f: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
    let found = bela_par::work::limited(limit, f);
    bela_core::interrupt::check_work()?;
    let failed = crate::build::take_pending_error().is_some();
    Ok(found.and_then(|(found, _)| found.ok()).filter(|_| !failed))
}

/// The explicit solutions of an equation of the first order for `f`, with the
/// constant `k`.
fn first_order(c: &Context, equation: &Expr, f: &Expr, k: &Expr) -> Result<Vec<Expr>> {
    let known = free(c, equation);
    if c.count_ops(equation) > LARGE {
        return Ok(vec![]);
    }
    let solve = || super::dsolve::dsolve_default(c, equation, f);
    let Some(found) = attempt(FIRST_ORDER, solve)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for s in found {
        if !is_eq(&s) || lhs(&s) != *f {
            continue;
        }
        let value = rhs(&s);
        if has(&value, f) || has_order(&value) || has_integral(&value) || has_infinity(&value) {
            continue;
        }
        let new: Vec<Expr> = free(c, &value)
            .into_iter()
            .filter(|s| !known.contains(s) && *s != f.args()[0])
            .collect();
        if let [constant] = new.as_slice() {
            out.push(plain_constant(c, &value, constant, k)?);
        }
    }
    Ok(out)
}

/// The solution with the constant `k`, and not `exp(k)`, where that is all
/// that it has of the constant.
pub(super) fn plain_constant(c: &Context, value: &Expr, constant: &Expr, k: &Expr) -> Result<Expr> {
    if has_where(value, |e| {
        is_func(e, crate::expr::Func::Exp) && has(e, constant)
    }) {
        let other = subs(c, value, constant, &log(c, k)?)?;
        let logarithm = |e: &Expr| is_func(e, crate::expr::Func::Log) && has(e, k);
        if !has_where(&other, logarithm) {
            return Ok(other);
        }
    }
    xreplace(value, &[(constant.clone(), k.clone())])
}

const POINTS: [(i64, i64); 7] = [
    (3, 10),
    (7, 5),
    (-4, 5),
    (23, 10),
    (-17, 5),
    (61, 7),
    (1, 7),
];

/// Values of the two constants, in fourths.
const CONSTANTS: [[i64; 2]; 4] = [[5, 7], [-6, 3], [9, -5], [-2, -10]];

/// At how many points `e` is zero, and at how many it isn't, for these values of
/// some symbols.
fn count_zeros(c: &Context, e: &Expr, x: &Expr, mut at: Vec<(Expr, Expr)>) -> (usize, usize) {
    sample_values(c, x, [e], &mut at);
    let terms = add_args(c, e);
    let (mut good, mut bad) = (0, 0);
    for (p, q) in POINTS {
        let mut there = at.clone();
        there.push((x.clone(), rat(c, p, q)));
        let parts: Option<Vec<_>> = terms.iter().map(|t| numeric(c, t, &there)).collect();
        let Some(parts) = parts else { continue };
        let size: f64 = parts.iter().map(|z| z.norm()).sum();
        let total = parts.iter().sum::<num_complex::Complex64>().norm();
        if total <= 1e-8 * size.max(1e-6) {
            good += 1;
        } else {
            bad += 1;
        }
    }
    (good, bad)
}

/// Whether `e` is zero, where a root can belong to another branch at a few of
/// the points.
pub(super) fn vanishes(c: &Context, e: &Expr, x: &Expr) -> bool {
    let (good, bad) = count_zeros(c, e, x, vec![]);
    good > 1 && good > 2 * bad
}

/// For which part of the values of the constants an expression is zero.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zero {
    ForAll,
    ForSome,
    ForNone,
}

/// The same as [`vanishes`] for several values of the constants `k`.
fn vanishes_for(c: &Context, e: &Expr, x: &Expr, k: &[Expr]) -> Zero {
    let (mut yes, mut no) = (0, 0);
    let choices = if k.iter().any(|k| has(e, k)) {
        CONSTANTS.len()
    } else {
        1
    };
    for values in &CONSTANTS[..choices] {
        let at = k
            .iter()
            .zip(values)
            .map(|(k, n)| (k.clone(), rat(c, *n, 4)))
            .collect();
        match count_zeros(c, e, x, at) {
            (good, bad) if good > 1 && good > 2 * bad => yes += 1,
            // No value, or one point at which nothing can be said.
            (good, bad) if good + bad < 2 => (),
            _ => no += 1,
        }
    }
    match (yes, no) {
        (0, _) => Zero::ForNone,
        (_, 0) => Zero::ForAll,
        _ => Zero::ForSome,
    }
}

/// Whether one of the explicit solutions of an equation of the second order with
/// roots or logarithms satisfies it for some values of its constants only: squaring
/// a relation adds branches, and each can be the right one for a part of them.
pub(super) fn holds_for_some(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solutions: &[Expr],
) -> Result<bool> {
    if !super::branches::has_branches(equation, func) {
        return Ok(false);
    }
    let Some(j) = Jet::of(c, equation, func)? else {
        return Ok(false);
    };
    let given = free(c, equation);
    let look = || -> Result<bool> {
        for s in solutions.iter().filter(|s| is_eq(s)) {
            let value = rhs(s);
            if lhs(s) != *func || has(&value, func) || has_order(&value) {
                continue;
            }
            let mut k: Vec<Expr> = free(c, &value)
                .into_iter()
                .filter(|s| !given.contains(s) && *s != j.x)
                .collect();
            crate::order::ordered(&mut k);
            let first = diff(c, &value, &j.x)?;
            let second = diff(c, &first, &j.x)?;
            if vanishes_for(c, &j.at(&value, &first, &second)?, &j.x, &k) == Zero::ForSome {
                return Ok(true);
            }
        }
        Ok(false)
    };
    Ok(attempt(WHOLE, look)?.unwrap_or(false))
}

/// `e` without the jumps that the antiderivatives of trigonometric and hyperbolic
/// functions have, as in `sqrt(sinh(x)**2)*coth(x)`: the root of a square is
/// taken for its base, or with `opposite` for the negative base. It has the
/// other sign on a part of the line, and so the caller has to look whether the
/// result is still a solution.
fn without_jumps(c: &Context, e: &Expr, opposite: bool) -> Result<Expr> {
    let found = roots_of_squares(c, e, is_periodic, |base| {
        c.trigsimp(base, "matching", false)
    })?;
    if found.is_empty() {
        return Ok(e.clone());
    }
    let smooth = with_signs(c, e, &found, opposite)?;
    // `cos(x)*tan(x)` has no value at the poles of the tangent.
    c.replace_walk(&smooth, true, &mut |n| {
        Ok(if is_mul(n) && has_where(n, is_periodic) {
            let short = c.trigsimp(n, "matching", false)?;
            Some(if short == *n && !has_where(n, is_hyperbolic) {
                c.trigsimp(n, "fu", false)?
            } else {
                short
            })
        } else {
            None
        })
    })
}

/// The roots in `e` of squares in which `wanted` is, and their bases to the
/// same power. The outer ones come first, as they contain the others.
pub(super) fn roots_of_squares(
    c: &Context,
    e: &Expr,
    wanted: impl Fn(&Expr) -> bool,
    short: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Vec<(Expr, Expr)>> {
    let mut pairs = vec![];
    for node in crate::traverse::post_order(std::slice::from_ref(e)) {
        let crate::expr::Node::Pow([base, power]) = node.node() else {
            continue;
        };
        let twice = m2(c, power, &int(c, 2));
        let odd = crate::assume::facts(&twice).odd() == Some(true);
        if !odd || !has_where(base, &wanted) {
            continue;
        }
        let (num, den) = numer_denom(c, &factor(c, &short(base)?)?);
        if let (Some(num), Some(den)) = (square_root(c, &num), square_root(c, &den)) {
            pairs.push((node.clone(), pow(c, &div(c, &num, &den), &twice)));
        }
    }
    pairs.reverse();
    Ok(pairs)
}

/// `e` with the bases that [`roots_of_squares`] found, all of them with the
/// same sign.
pub(super) fn with_signs(
    c: &Context,
    e: &Expr,
    found: &[(Expr, Expr)],
    opposite: bool,
) -> Result<Expr> {
    let pairs: Vec<(Expr, Expr)> = found
        .iter()
        .map(|(root, base)| {
            let base = if opposite { neg(c, base) } else { base.clone() };
            (root.clone(), base)
        })
        .collect();
    subs_dict(c, e, &pairs)
}

fn is_hyperbolic(e: &Expr) -> bool {
    use Func::{Cosh, Coth, Csch, Sech, Sinh, Tanh};
    [Sinh, Cosh, Tanh, Coth, Sech, Csch]
        .iter()
        .any(|&f| is_func(e, f))
}

fn is_periodic(e: &Expr) -> bool {
    use Func::{Cos, Cosh, Cot, Coth, Csc, Csch, Sec, Sech, Sin, Sinh, Tan, Tanh};
    [
        Sin, Cos, Tan, Cot, Sec, Csc, Sinh, Cosh, Tanh, Coth, Sech, Csch,
    ]
    .iter()
    .any(|&f| is_func(e, f))
}

/// The base of a square, if every factor is one or a real number.
fn square_root(c: &Context, e: &Expr) -> Option<Expr> {
    let mut out = vec![];
    for factor in mul_args(c, e) {
        if crate::assume::facts(&factor).real() == Some(true) && free(c, &factor).is_empty() {
            out.push(sqrt(c, &factor));
            continue;
        }
        let crate::expr::Node::Pow([base, power]) = factor.node() else {
            return None;
        };
        if crate::assume::facts(power).even() != Some(true) {
            return None;
        }
        out.push(pow(c, base, &div(c, power, &int(c, 2))));
    }
    Some(mul(c, out))
}

/// Whether a function satisfies the equation.
fn solves(c: &Context, j: &Jet, value: &Expr) -> Result<bool> {
    let first = diff(c, value, &j.x)?;
    let second = diff(c, &first, &j.x)?;
    Ok(vanishes(c, &j.at(value, &first, &second)?, &j.x))
}

/// Whether the function that `s` gives, or defines by a relation, satisfies the
/// equation.
fn satisfies(c: &Context, j: &Jet, func: &Expr, s: &Expr) -> Result<bool> {
    let along = |e: &Expr, slope: &Expr| -> Result<Expr> {
        Ok(a2(c, &diff(c, e, &j.x)?, &m2(c, slope, &diff(c, e, &j.y)?)))
    };
    let (value, first) = if lhs(s) == *func && !has(&rhs(s), func) {
        (rhs(s), diff(c, &rhs(s), &j.x)?)
    } else {
        let relation = sub(c, &lhs(s), &rhs(s));
        let relation = xreplace(&relation, &[(func.clone(), j.y.clone())])?;
        let by = diff(c, &relation, &j.y)?;
        let slope = neg(c, &div(c, &diff(c, &relation, &j.x)?, &by));
        (j.y.clone(), slope)
    };
    let second = along(&first, &first)?;
    let left = j.at(&value, &first, &second)?;
    Ok(is_zero(c, &left) || vanishes(c, &left, &j.x))
}

/// An integral that is right, evaluated if possible.
pub(super) fn primitive(c: &Context, of: &Expr, x: &Expr) -> Result<Expr> {
    let series = |e: &Expr| is_func(e, Func::Hyper) || is_func(e, Func::Meijerg);
    if has_where(of, series) || c.count_ops(of) > LARGE {
        return integral(c, of, x);
    }
    // Not the cases in which a constant is zero.
    let mut there = vec![];
    for s in free(c, of) {
        if s != *x && crate::assume::facts(&s).zero().is_none() {
            there.push((
                s,
                c.dummy(None, &[(crate::assume::Fact::Nonzero, true)], None)?,
            ));
        }
    }
    let back: Vec<_> = there.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
    let general = xreplace(of, &there)?;
    let found = attempt(INTEGRAL, || xreplace(&integrate(c, &general, x)?, &back))?;
    let found = found.filter(|found| {
        !has_integral(found)
            && !has_infinity(found)
            && !has_where(found, |e| {
                is_kind(e, crate::expr::Compound::RootSum)
                    || is_func(e, crate::expr::Func::Piecewise)
                    || is_func(e, crate::expr::Func::ExpPolar)
            })
            && diff(c, found, x).is_ok_and(|slope| vanishes(c, &sub(c, &slope, of), x))
    });
    match found {
        Some(found) => Ok(found),
        None => integral(c, of, x),
    }
}

/// Homogeneous in `y`: `z = y'/y`.
fn logarithmic(
    c: &Context,
    j: &Jet,
    k: &[Expr],
    start: Option<&Start>,
) -> Result<Option<Vec<Expr>>> {
    let z = unknown(c, "z", &j.x)?;
    let slope = diff(c, &z, &j.x)?;
    let acceleration = a2(c, &slope, &powi(c, &z, 2));
    let equation = j.at(&c.one(), &z, &acceleration)?;
    let mut out = vec![];
    for value in first_order(c, &expand(c, &equation)?, &z, &k[0])? {
        let second = a2(c, &diff(c, &value, &j.x)?, &powi(c, &value, 2));
        if !vanishes(c, &j.at(&c.one(), &value, &second)?, &j.x) {
            continue;
        }
        let Some(start) = start else {
            let inner = primitive(c, &value, &j.x)?;
            let found = m2(c, &k[1], &exp(c, &inner)?);
            let smooth = without_jumps(c, &found, false)?;
            out.push(if smooth != found && solves(c, j, &smooth)? {
                smooth
            } else {
                found
            });
            continue;
        };
        if start.y.is_zero() {
            return Ok(None);
        }
        let begin = div(c, &start.p, &start.y);
        for value in motion::fixed(c, &value, &j.x, &k[0], &start.x, &begin)? {
            let inner = primitive(c, &value, &j.x)?;
            let there = subs(c, &inner, &j.x, &start.x)?;
            if has_infinity(&there) {
                continue;
            }
            let found = m2(c, &start.y, &exp(c, &sub(c, &inner, &there))?);
            let smooth = without_jumps(c, &exp(c, &inner)?, false)?;
            let begin = subs(c, &smooth, &j.x, &start.x)?;
            let smooth = m2(c, &start.y, &div(c, &smooth, &begin));
            let agrees = !has_infinity(&smooth)
                && solves(c, j, &smooth)?
                && motion::begins(c, &smooth, &j.x, start)?;
            out.push(if agrees { smooth } else { found });
        }
    }
    Ok((!out.is_empty()).then_some(out))
}

/// The solutions of the equation, or with the data those that meet them.
pub(super) fn solve(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    k: &[Expr],
    start: Option<Start>,
) -> Result<Vec<Expr>> {
    let found = attempt(WHOLE, || reduced(c, equation, func, k, start))?;
    Ok(found.unwrap_or_default())
}

fn reduced(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    k: &[Expr],
    start: Option<Start>,
) -> Result<Vec<Expr>> {
    let Some(j) = Jet::of(c, equation, func)? else {
        return Ok(vec![]);
    };
    if j.is_linear(c)? {
        return Ok(vec![]);
    }
    if let Some(start) = &start
        && start.p.is_zero()
        && !has(&j.e, &j.x)
        && is_zero(c, &j.at(&start.y, &c.zero(), &c.zero())?)
    {
        return Ok(vec![eq(c, func, &start.y)?]);
    }
    let explicit = |values: Vec<Expr>| -> Result<Vec<Expr>> {
        values.iter().map(|v| eq(c, func, v)).collect()
    };
    let mut best = Best {
        func,
        found: None,
        constant: None,
    };
    if start.is_none() && is_zero(c, &j.at(&j.y, &c.zero(), &c.zero())?) {
        best.constant = Some(k);
    }
    let scalings = scaling::scalings(c, &j)?;
    if scalings.iter().any(|s| matches!(s, Scaling::Function))
        && let Some(values) = logarithmic(c, &j, k, start.as_ref())?
        && best.is_explicit(explicit(values)?)
    {
        return best.all(c);
    }
    if !has(&j.e, &j.x) && best.is_explicit(motion::solve(c, &j, func, k, start.as_ref())?) {
        return best.all(c);
    }
    if !has(&j.e, &j.y)
        && best.is_explicit(explicit(motion::quadrature(c, &j, k, start.as_ref())?)?)
    {
        return best.all(c);
    }
    for scaling in scalings {
        if let Scaling::Both(n) = scaling
            && best.is_explicit(motion::scaled(c, &j, func, k, &n, start.as_ref())?)
        {
            return best.all(c);
        }
    }
    if start.is_none() {
        best.is_explicit(exact::solve(c, &j, func, k)?);
    }
    best.all(c)
}

/// The solutions in the best form that a reduction gave: explicit, implicit,
/// or with an integral.
struct Best<'a> {
    func: &'a Expr,
    found: Option<(u8, Vec<Expr>)>,
    /// The constants of the solutions, where every constant is a solution.
    constant: Option<&'a [Expr]>,
}

impl Best<'_> {
    fn is_explicit(&mut self, found: Vec<Expr>) -> bool {
        if found.is_empty() {
            return false;
        }
        let form = if found.iter().any(has_integral) {
            2
        } else {
            u8::from(found.iter().any(|s| lhs(s) != *self.func))
        };
        if self.found.as_ref().is_none_or(|(other, _)| form < *other) {
            self.found = Some((form, found));
        }
        form == 0
    }

    /// The solutions with the constant ones that a division by the slope
    /// loses.
    fn all(self, c: &Context) -> Result<Vec<Expr>> {
        let Some((_, mut found)) = self.found else {
            return Ok(vec![]);
        };
        let Some(k) = self.constant else {
            return Ok(found);
        };
        let x = &self.func.args()[0];
        let holds_them = |s: &Expr| {
            lhs(s) == *self.func
                && k.iter().any(|one| {
                    subs(c, &rhs(s), one, &c.zero()).is_ok_and(|e| {
                        !has(&e, x) && !has_infinity(&e) && k.iter().any(|k| has(&e, k))
                    })
                })
        };
        if !found.iter().any(holds_them) {
            found.push(eq(c, self.func, &k[0])?);
        }
        let _ = crate::build::take_pending_error();
        Ok(found)
    }
}

/// Without solving anything: whether one of the reductions applies.
pub(super) fn reduction_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    if p.order() != 2 {
        return Ok(None);
    }
    let Some(j) = Jet::of(c, &p.eq, &p.func)? else {
        return Ok(None);
    };
    if j.is_linear(c)? {
        return Ok(None);
    }
    let applies = !has(&j.e, &j.x)
        || !has(&j.e, &j.y)
        || !scaling::scalings(c, &j)?.is_empty()
        || exact::integral(c, &j)?.is_some();
    Ok(applies.then_some(Matched::Reduction))
}

pub(super) fn reduction_solution(p: &OdeProblem) -> Result<Vec<Expr>> {
    solve(&p.c, &p.eq, &p.func, &p.numbered_constants(2), None)
}

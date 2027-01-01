//! Solutions of an equation with roots, logarithms, or inverse functions of
//! the unknown function. Squaring and inverting keep all solutions but can add
//! some that hold on another branch only.
use num_complex::Complex64;

mod jets;

use super::util::*;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::solve::SolveFlags;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// Values of the independent variable, and of the constants and parameters.
/// [`between_breaks`] adds others, so that these need not be on all sides of the
/// points where the branch changes.
const POINTS: [(i64, i64); 12] = [
    (2, 5),
    (19, 10),
    (-13, 10),
    (31, 10),
    (-47, 10),
    (1, 20),
    (-1, 20),
    (73, 10),
    (-91, 10),
    (201, 10),
    (1003, 1),
    (-997, 1),
];
/// Points at a greater distance from zero are far away.
const FAR: i64 = 100;
const CONSTANTS: [[(i64, i64); 2]; 4] = [
    // re, im, both in tenths
    [(23, 0), (7, 0)],
    [(-17, 0), (-6, 0)],
    [(6, 9), (-8, 5)],
    [(-41, 0), (35, 0)],
];
/// Values of the independent variable for a power series around zero.
const NEAR: [(i64, i64); 2] = [(1, 1000), (-1, 1000)];
/// How often the signs of the constants and parameters are chosen, for all
/// combinations of the first three.
const SIGNS: usize = 8;
/// How many of these have to show that a solution is false.
const REFUTED: usize = 12;

/// Solve an equation with branches for a derivative without looking at them:
/// a root may be the right one on a part of the line, and the solutions of
/// the differential equation are checked by [`without_false`].
pub(super) fn unchecked(equation: &Expr, func: &Expr) -> SolveFlags {
    let branches = has_branches(equation, func);
    SolveFlags {
        check: !branches,
        any_branch: branches,
        ..SolveFlags::default()
    }
}

/// Whether `e` has a function of `func` with several branches.
fn has_branches(e: &Expr, func: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| match n.node() {
            Node::Pow([base, p]) => {
                has(base, func) && crate::assume::facts(p).integer() != Some(true)
            }
            Node::Func(
                Func::Log
                | Func::Abs
                | Func::Asin
                | Func::Acos
                | Func::Atan
                | Func::Acot
                | Func::Asinh
                | Func::Acosh
                | Func::Atanh
                | Func::Acoth
                | Func::LambertW,
                a,
            ) => has(&a[0], func),
            _ => false,
        })
}

/// What is left of the solutions, and whether those taken out leave a nonzero
/// number in the equation for all values of their constants.
pub(super) struct Kept {
    pub solutions: Vec<Expr>,
    pub refuted_everywhere: bool,
}

/// The work to look at one solution of an equation without branches.
const INVERTED: u64 = 1_000_000;
/// The same for one that no inverse gave.
const PLAIN: u64 = 40_000;

/// Whether an explicit solution can come from another branch of the inverse
/// that gave it: solving a relation for the function can return several, or
/// one with `LambertW`.
fn inverted(func: &Expr, solution: &Expr, several: bool) -> bool {
    if !is_eq(solution) || lhs(solution) != *func {
        return false;
    }
    let value = rhs(solution);
    has_func(&value, Func::LambertW) || (several && has_branches(&value, &func.args()[0]))
}

/// `solutions` without those for which `equation` is not zero at any point, for
/// any values of the constants and parameters tried. One that holds for some
/// of them or on a part of the line is kept, and so is one that can't be
/// decided.
pub(super) fn without_false(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solutions: Vec<Expr>,
) -> Kept {
    let mut kept = Kept {
        solutions: vec![],
        refuted_everywhere: true,
    };
    let plain = !has_branches(equation, func);
    let several = solutions.len() > 1;
    let given = free(c, equation);
    // Without constants of its own.
    let known = |s: &Expr| free(c, &rhs(s)).iter().all(|k| given.contains(k));
    for s in solutions {
        // An identity says nothing about the function.
        if !is_eq(&s) {
            kept.refuted_everywhere = false;
            continue;
        }
        if several && lhs(&s) == *func && is_infinite(&rhs(&s)) {
            continue;
        }
        // A power series is right near its point only: see `series_fit`.
        if has_order(&s) {
            // Comparing a series with the function can leave one, and proves nothing.
            let _ = crate::build::take_pending_error();
            kept.solutions.push(s);
            continue;
        }
        let work = if plain && !inverted(func, &s, several) {
            PLAIN
        } else {
            INVERTED
        };
        let found = bela_par::work::limited(work, || judge(c, equation, func, &s));
        let _ = crate::build::take_pending_error();
        let Some((verdict, _)) = found else {
            kept.solutions.push(s);
            continue;
        };
        match verdict {
            Verdict::Never => (),
            Verdict::Undefined if plain => kept.solutions.push(s),
            Verdict::False | Verdict::Undefined => kept.refuted_everywhere = false,
            Verdict::Holds | Verdict::Open
                if known(&s) && false_on_line(c, equation, func, &s, false) =>
            {
                kept.refuted_everywhere = false;
            }
            Verdict::Holds | Verdict::Open => kept.solutions.push(s),
        }
    }
    kept
}

/// Whether a solution has no value, and not only in one of several cases.
pub(super) fn is_infinite(e: &Expr) -> bool {
    has_infinity(e) && !has_func(e, Func::Piecewise)
}

/// Those of `solutions` that were seen to hold somewhere.
pub(super) fn holding(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solutions: Vec<Expr>,
) -> Vec<Expr> {
    let given = free(c, equation);
    let known = |s: &Expr| free(c, &rhs(s)).iter().all(|k| given.contains(k));
    let holds = |s: &Expr| {
        let found = bela_par::work::limited(INVERTED, || judge(c, equation, func, s));
        let failed = crate::build::take_pending_error().is_some();
        !failed
            && matches!(found, Some((Verdict::Holds, _)))
            && !false_on_line(c, equation, func, s, known(s))
    };
    solutions
        .into_iter()
        .filter(|s| is_eq(s) && holds(s))
        .collect()
}

/// Whether a solution is false at all real points where it is real, for all real
/// constants tried. `-sqrt(1 - x**2)` in `f = x*f' + sqrt(f'**2 + 1)` is: it solves the
/// equation for `|x| > 1`, where it is imaginary. With `half`, also whether it
/// is false at all those on one side of zero.
fn false_on_line(c: &Context, equation: &Expr, func: &Expr, solution: &Expr, half: bool) -> bool {
    /// How many points have to show it.
    const ENOUGH: usize = 3;
    if !has_branches(equation, func) || lhs(solution) != *func || has_order(solution) {
        return false;
    }
    let value = rhs(solution);
    let x = &func.args()[0];
    let mut others: Vec<Expr> = free(c, equation).into_iter().collect();
    others.extend(free(c, &value));
    others.retain(|s| s != x);
    crate::order::ordered(&mut others);
    others.dedup();
    let number = |e: &Expr| {
        let z = crate::numeric::complex_value_evalf_bounded(c, e, 64);
        let failed = crate::build::take_pending_error().is_some();
        z.filter(|z| !failed && z.re.is_finite() && z.im.is_finite())
    };
    let look = || {
        let Some(left) = residual(c, equation, func, solution) else {
            return false;
        };
        let terms = c.make_add_args(&left);
        let choices = if others.is_empty() {
            1
        } else {
            CONSTANTS.len() + SIGNS
        };
        // For negative and for positive points.
        let (mut refuted, mut fits) = ([0; 2], [false; 2]);
        for n in 0..choices {
            let at = sample(c, &others, n);
            if at.values().any(|v| has(v, &c.imaginary_unit())) {
                continue;
            }
            let mut places: Vec<Expr> = POINTS.iter().map(|&(p, q)| rat(c, p, q)).collect();
            places.extend(between_breaks(c, &c.xreplace_one(&value, &at), x));
            for place in places {
                let side = usize::from(crate::assume::facts(&place).positive() == Some(true));
                let mut at = at.clone();
                at.insert(x.clone(), place);
                let real = number(&c.xreplace_one(&value, &at))
                    .is_some_and(|z| z.im.abs() <= 1e-12 * (1.0 + z.re.abs()));
                if !real {
                    continue;
                }
                let parts = terms.iter().map(|t| number(&c.xreplace_one(t, &at)));
                let Some(parts) = parts.collect::<Option<Vec<_>>>() else {
                    continue;
                };
                let size: f64 = parts.iter().map(|z| z.norm()).sum();
                if parts.iter().sum::<Complex64>().norm() <= 1e-7 * size {
                    if !half {
                        return false;
                    }
                    fits[side] = true;
                }
                // Below that rounding can decide.
                refuted[side] += usize::from(size > 1e-3);
            }
        }
        if half && (0..2).any(|side| !fits[side] && refuted[side] >= ENOUGH) {
            return true;
        }
        fits == [false; 2] && refuted[0] + refuted[1] >= ENOUGH
    };
    let is_false = bela_par::work::limited(INVERTED, look);
    let _ = crate::build::take_pending_error();
    is_false.is_some_and(|(is_false, _)| is_false)
}

/// Whether an explicit solution is seen to satisfy the equation next to `point`
/// on the real line.
pub(super) fn holds_near(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solution: &Expr,
    point: &Expr,
) -> bool {
    let x = &func.args()[0];
    let Some(left) = residual(c, equation, func, solution) else {
        return false;
    };
    let holds = [1, -1].iter().any(|&side| {
        let near = a2(c, point, &rat(c, side, 1000));
        subs(c, &left, x, &near)
            .is_ok_and(|e| e.is_zero() || left_at(c, &e, x, &[(0, 1)], 1e-9, 1) == Verdict::Holds)
    });
    let _ = crate::build::take_pending_error();
    holds
}

/// Whether `e`, what a solution of a system leaves in one of its equations, is
/// zero somewhere (`Some(true)`) or not zero at any of enough points
/// (`Some(false)`). `None` if that isn't decided.
pub(super) fn vanishes_somewhere(c: &Context, e: &Expr, x: &Expr) -> Option<bool> {
    let (verdict, used) = bela_par::work::limited(INVERTED, || {
        if e.is_zero() || c.expand_(e).is_zero() {
            Verdict::Holds
        } else if is_nonzero_number(e) || is_infinite(e) {
            Verdict::Never
        } else {
            left_at(c, e, x, &POINTS, 1e-7, REFUTED)
        }
    });
    let failed = crate::build::take_pending_error().is_some();
    if used.is_none() || failed {
        return None;
    }
    match verdict {
        Verdict::Holds => Some(true),
        Verdict::Never | Verdict::False => Some(false),
        Verdict::Undefined | Verdict::Open => None,
    }
}

/// What a solution leaves in the equation.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Verdict {
    /// The same nonzero number everywhere.
    Never,
    /// No value.
    Undefined,
    /// Not zero at any of enough points.
    False,
    /// Zero at one.
    Holds,
    /// Not decided.
    Open,
}

fn judge(c: &Context, equation: &Expr, func: &Expr, solution: &Expr) -> Verdict {
    let x = &func.args()[0];
    let long = jets::is_long(c, &rhs(solution));
    if !long && let Some(e) = residual(c, equation, func, solution) {
        return if is_nonzero_number(&e) {
            Verdict::Never
        } else if matches!(
            e.node(),
            Node::Special(Special::NaN | Special::ComplexInfinity)
        ) {
            Verdict::Undefined
        } else if e.is_zero() {
            Verdict::Holds
        } else {
            left_at(c, &e, x, &POINTS, 1e-7, REFUTED)
        };
    }
    let Some(jets) = jets::Jets::of(c, equation, func, solution) else {
        return Verdict::Open;
    };
    let breaks = c.add_(jets.values.iter().map(|(_, e)| e.clone()).collect());
    examine(c, &jets.others, x, &breaks, &POINTS, 1e-7, REFUTED, |at| {
        jets.at(c, x, at)
    })
}

/// Whether power series around zero solve the equation near there, and not
/// one with another branch.
pub(super) fn series_fit(c: &Context, equation: &Expr, func: &Expr, series: &[Expr]) -> bool {
    !has_branches(equation, func)
        || series.iter().all(|s| {
            let cut = super::util::eq(c, &lhs(s), &c.remove_o(&rhs(s)));
            let Some(e) = cut.ok().and_then(|s| residual(c, equation, func, &s)) else {
                return false;
            };
            let fits = !is_nonzero_number(&e) && !nonzero_at(c, &e, func, &NEAR, 1e-6, 1);
            let _ = crate::build::take_pending_error();
            fits
        })
}

/// Whether an explicit solution leaves a nonzero number in the equation at
/// `point`.
pub(super) fn fails_at(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    solution: &Expr,
    point: &Expr,
) -> bool {
    let there = residual(c, equation, func, solution)
        .and_then(|e| subs(c, &e, &func.args()[0], point).ok());
    let fails = there.is_some_and(|e| {
        free(c, &e).is_empty()
            && (is_nonzero_number(&e) || nonzero_at(c, &e, func, &[(0, 1)], 1e-9, 1))
    });
    let _ = crate::build::take_pending_error();
    fails
}

/// Whether the slope of an implicit solution at `f(point) = value` leaves a
/// nonzero number in an equation of the first order.
pub(super) fn slope_fails(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    relation: &Expr,
    point: &Expr,
    value: &Expr,
) -> bool {
    let x = &func.args()[0];
    let known = diff(c, func, x).ok();
    if derivatives(equation)
        .iter()
        .any(|d| Some(d) != known.as_ref())
    {
        return false;
    }
    let p = dummy(c, "p");
    let left = || -> crate::Result<Expr> {
        let slope = diff(c, func, x)?;
        let there = |e: &Expr| subs(c, &subs(c, e, func, value)?, x, point);
        let change = diff(c, &sub(c, &lhs(relation), &rhs(relation)), x)?;
        let change = subs(c, &change, &slope, &p)?;
        let along = there(&subs(c, &change, &p, &c.zero())?)?;
        let across = there(&diff(c, &change, &p)?)?;
        let found = neg(c, &div(c, &along, &across));
        let equation = if is_eq(equation) {
            sub(c, &lhs(equation), &rhs(equation))
        } else {
            equation.clone()
        };
        subs(c, &there(&subs(c, &equation, &slope, &p)?)?, &p, &found)
    };
    let fails = left().is_ok_and(|e| {
        free(c, &e).is_empty()
            && !has_where(&e, is_derivative)
            && (is_nonzero_number(&e) || nonzero_at(c, &e, func, &[(0, 1)], 1e-9, 1))
    });
    let _ = crate::build::take_pending_error();
    fails
}

fn residual(c: &Context, equation: &Expr, func: &Expr, solution: &Expr) -> Option<Expr> {
    if lhs(solution) != *func {
        return None;
    }
    let value = rhs(solution);
    let known = crate::traverse::post_order(std::slice::from_ref(&value))
        .iter()
        .all(|n| !matches!(n.node(), Node::Compound(..) | Node::Apply(..)));
    if !known {
        return None;
    }
    let equation = if matches!(
        equation.node(),
        Node::Compound(crate::Compound::Equality, _)
    ) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let there = subs(c, &equation, func, &value).ok()?;
    c.doit(&there).ok()
}

fn is_nonzero_number(e: &Expr) -> bool {
    crate::assume::is_number(e)
        && atoms_where(e, is_float_lit).is_empty()
        && crate::assume::facts(e).zero() == Some(false)
}

/// A point in each of the intervals between the real zeros of what `e` has
/// below roots and logarithms, when these are polynomials in `x`: a branch
/// changes only there. It is not the middle, where a false solution that is an
/// even function can fit by accident.
fn between_breaks(c: &Context, e: &Expr, x: &Expr) -> Vec<Expr> {
    use bela_polys::domain::Dom;
    let mut breaks = Vec::<Expr>::new();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let inner = match n.node() {
            Node::Pow([base, p]) if crate::assume::facts(p).integer() != Some(true) => base,
            Node::Func(Func::Log | Func::Abs | Func::Sign | Func::Arg, a) => &a[0],
            _ => continue,
        };
        if !has(inner, x) {
            continue;
        }
        let (num, den) = c.as_numer_denom(inner);
        for part in [num, den].iter().filter(|p| has(p, x)) {
            let Ok(p) = c.poly_new(part, std::slice::from_ref(x), None) else {
                continue;
            };
            if !matches!(p.dom, Dom::ZZ | Dom::QQ) || c.poly_degree(&p, 0).is_none_or(|d| d > 12) {
                continue;
            }
            let Ok(roots) = c.poly_real_roots(&p) else {
                let _ = crate::build::take_pending_error();
                continue;
            };
            breaks.extend(roots.into_iter().map(|(r, _)| r));
        }
    }
    let mut ordered = Vec::new();
    'insert: for root in breaks {
        let mut index = 0;
        for existing in &ordered {
            match (c.is_lt(&root, existing), c.is_lt(existing, &root)) {
                (Some(true), _) => break,
                (_, Some(true)) => index += 1,
                // Equal or not comparable: don't fabricate an interval.
                _ => continue 'insert,
            }
        }
        ordered.insert(index, root);
    }
    let (Some(first), Some(last)) = (ordered.first(), ordered.last()) else {
        return vec![];
    };
    let mut points = vec![c.sub_(first, &c.one()), c.add2_(last, &c.one())];
    let part = rat(c, 8, 13);
    points.extend(
        ordered
            .windows(2)
            .map(|w| a2(c, &w[0], &m2(c, &part, &sub(c, &w[1], &w[0])))),
    );
    points
}

/// Whether `e` is not zero wherever it has a value, at `enough` points.
fn nonzero_at(
    c: &Context,
    e: &Expr,
    func: &Expr,
    points: &[(i64, i64)],
    tolerance: f64,
    enough: usize,
) -> bool {
    left_at(c, e, &func.args()[0], points, tolerance, enough) == Verdict::False
}

fn left_at(
    c: &Context,
    e: &Expr,
    x: &Expr,
    points: &[(i64, i64)],
    tolerance: f64,
    enough: usize,
) -> Verdict {
    let mut others: Vec<Expr> = free(c, e).into_iter().filter(|s| s != x).collect();
    crate::order::ordered(&mut others);
    let terms = c.make_add_args(e);
    examine(c, &others, x, e, points, tolerance, enough, |at| {
        if c.xreplace_one(e, at).is_zero() {
            return Some(vec![c.zero()]);
        }
        Some(terms.iter().map(|t| c.xreplace_one(t, at)).collect())
    })
}

/// A value below this is the rounding error of a sum that cancels: the sum is
/// evaluated with a hundred digits or more until one of its own is known.
const NOISE: f64 = 1e-60;

/// Whether `e` has a value at one or more choices of its symbols, and none that
/// is seen to differ from zero. It can be a zero that isn't proved, as
/// `sin(x)**2 + cos(x)**2 - 1`.
pub(super) fn seems_zero(c: &Context, e: &Expr) -> bool {
    if e.as_number().is_some() {
        return e.is_zero();
    }
    let mut parameters: Vec<Expr> = free(c, e).into_iter().collect();
    crate::order::ordered(&mut parameters);
    let mut seen = false;
    for n in 0..CONSTANTS.len() + SIGNS {
        let at: Vec<(Expr, Expr)> = sample(c, &parameters, n).into_iter().collect();
        if let Some(value) = super::riccati::linearization::numeric(c, e, &at) {
            if value.norm() > NOISE {
                return false;
            }
            seen = true;
        }
    }
    seen
}

/// Whether two values differ at every choice of their parameters where they
/// have a value, and at one at least.
pub(super) fn never_equal(c: &Context, a: &Expr, b: &Expr) -> bool {
    let difference = sub(c, a, b);
    let mut parameters: Vec<Expr> = free(c, &difference).into_iter().collect();
    crate::order::ordered(&mut parameters);
    let choices = if parameters.is_empty() {
        1
    } else {
        CONSTANTS.len() + SIGNS
    };
    let mut differ = false;
    for n in 0..choices {
        let at: Vec<(Expr, Expr)> = sample(c, &parameters, n).into_iter().collect();
        let value = |e: &Expr| super::riccati::linearization::numeric(c, e, &at);
        let (Some(a), Some(b)) = (value(a), value(b)) else {
            continue;
        };
        let apart = (a - b).norm();
        if apart <= NOISE || apart <= 1e-9 * (a.norm() + b.norm()) {
            return false;
        }
        differ = true;
    }
    differ
}

/// Values for the symbols `others`, the sample with the number `n`.
fn sample(c: &Context, others: &[Expr], n: usize) -> crate::hash::ExprMap<Expr> {
    let mut at = crate::hash::ExprMap::default();
    for (i, s) in others.iter().enumerate() {
        let known = crate::assume::facts(s);
        let (re, im) = if let Some(values) = CONSTANTS.get(n) {
            values[i % 2]
        } else {
            let size = [27, 9, 14][i % 3];
            let negative = (n - CONSTANTS.len()) >> (i % 3) & 1 == 1;
            (if negative { -size } else { size }, 0)
        };
        let re = re + (11 * (i / 2) as i64) * if n < CONSTANTS.len() { 1 } else { re.signum() };
        let plain = known.complex().is_none() && known.extended_real().is_none();
        let mut value = if known.integer() == Some(true) {
            int(c, re / 5)
        } else {
            rat(c, re, 10)
        };
        if known.positive() == Some(true) || known.nonnegative() == Some(true) {
            value = c.func_(Func::Abs, vec![value]);
        } else if plain && im != 0 {
            value = add(c, vec![value, m2(c, &rat(c, im, 10), &c.imaginary_unit())]);
        }
        at.insert(s.clone(), value);
    }
    at
}

/// Whether the sum of `terms` is zero at one of the points, or at none of
/// those where it has a value, if there are `enough`. The branches can change
/// where `form` has them.
#[allow(clippy::too_many_arguments)]
fn examine(
    c: &Context,
    others: &[Expr],
    x: &Expr,
    form: &Expr,
    points: &[(i64, i64)],
    tolerance: f64,
    enough: usize,
    terms: impl Fn(&crate::hash::ExprMap<Expr>) -> Option<Vec<Expr>>,
) -> Verdict {
    let mut refuted = 0;
    let mut fits_in_the_limit = false;
    // Near one point, for a series, some terms are always small.
    let whole_line = enough > 1;
    let signs = if others.is_empty() { 0 } else { SIGNS };
    for n in 0..CONSTANTS.len() + signs {
        let at = sample(c, others, n);
        let mut places: Vec<Expr> = points.iter().map(|&(p, q)| rat(c, p, q)).collect();
        if enough > 1 {
            places.extend(between_breaks(c, &c.xreplace_one(form, &at), x));
        }
        for (i, place) in places.into_iter().enumerate() {
            let far = points.get(i).is_some_and(|&(p, q)| p.abs() > FAR * q);
            let mut at = at.clone();
            at.insert(x.clone(), place);
            let value = |e: &Expr| -> Option<Complex64> {
                let z = crate::numeric::complex_value_evalf_bounded(c, e, 64);
                let failed = crate::build::take_pending_error().is_some();
                z.filter(|z| !failed && z.re.is_finite() && z.im.is_finite())
            };
            let Some(there) = terms(&at) else {
                continue;
            };
            let Some(parts) = there.iter().map(value).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let size: f64 = parts.iter().map(|z| z.norm()).sum();
            // Below the smallest float, but not zero.
            if size == 0.0 && there.iter().any(|e| !e.is_zero()) {
                continue;
            }
            let fits = parts.iter().sum::<Complex64>().norm() <= tolerance * size;
            // So small that rounding can decide, as where a solution decays. Only
            // the linear part of the equation counts there, so that a false
            // solution can fit too.
            if size > 0.0 && size < 1e-3 {
                fits_in_the_limit |= fits;
                continue;
            }
            // Far away only the largest parts count, and where a term hardly counts
            // the solution can be one of the equation without it.
            let least = parts
                .iter()
                .map(|z| z.norm())
                .filter(|&z| z > 0.0)
                .fold(f64::INFINITY, f64::min);
            if fits && whole_line && (far || least < 10.0 * tolerance * size) {
                fits_in_the_limit = true;
                continue;
            }
            if fits {
                return Verdict::Holds;
            }
            refuted += 1;
        }
    }
    if refuted >= enough {
        Verdict::False
    } else if fits_in_the_limit && refuted == 0 {
        Verdict::Holds
    } else {
        Verdict::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_false_solution_is_left_out() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let f = c
            .apply(
                &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
                std::slice::from_ref(&x),
            )
            .unwrap();
        // f' = 2*f, with C1*exp(2*x) and the false C1*exp(3*x) + 1
        let slope = crate::ode::util::diffn(&c, &f, &x, 1).unwrap();
        let equation = sub(&c, &slope, &m2(&c, &int(&c, 2), &f));
        let growth = |rate: i64, rest: i64| {
            let power = exp(&c, &m2(&c, &int(&c, rate), &x)).unwrap();
            let value = a2(&c, &m2(&c, &c.symbol("C1"), &power), &int(&c, rest));
            crate::ode::util::eq(&c, &f, &value).unwrap()
        };
        let left = |s: Expr| without_false(&c, &equation, &f, vec![s]).solutions.len();
        assert_eq!(left(growth(2, 0)), 1);
        assert_eq!(left(growth(3, 1)), 0);
        // The same as relations: log(f) = k*x + C1, and C1*f = exp(k*x).
        let relation = |a: Expr, b: Expr| crate::ode::util::eq(&c, &a, &b).unwrap();
        for (rate, right) in [(2, 1), (3, 0)] {
            let power = m2(&c, &int(&c, rate), &x);
            let line = a2(&c, &power, &c.symbol("C1"));
            assert_eq!(left(relation(log(&c, &f).unwrap(), line)), right);
            let product = m2(&c, &c.symbol("C1"), &f);
            assert_eq!(left(relation(product, exp(&c, &power).unwrap())), right);
            // It holds on its curve only, and nothing is said about it.
            assert_eq!(left(relation(powi(&c, &f, 2), power)), 1);
        }
        // f = x*f' + sqrt(f'**2 + 1): of (1 -+ x**2)/sqrt(1 - x**2), the second
        // fits at x = 0 only.
        let under = a2(&c, &powi(&c, &slope, 2), &c.one());
        let line = sub(&c, &sub(&c, &f, &m2(&c, &x, &slope)), &sqrt(&c, &under));
        let square = powi(&c, &x, 2);
        for (sign, right) in [(-1, 1), (1, 0)] {
            let top = a2(&c, &c.one(), &m2(&c, &int(&c, sign), &square));
            let value = div(&c, &top, &sqrt(&c, &sub(&c, &c.one(), &square)));
            let found = holding(&c, &line, &f, vec![relation(f.clone(), value)]);
            assert_eq!(found.len(), right);
        }
        // f' = f*(1 + f), with C1*exp(x): right for its linear part only, which
        // is all that is left at large negative x.
        let above = sub(&c, &sub(&c, &slope, &f), &powi(&c, &f, 2));
        let value = m2(&c, &c.symbol("C1"), &exp(&c, &x).unwrap());
        assert!(holding(&c, &above, &f, vec![relation(f.clone(), value)]).is_empty());
        // x*f' = f + x, with f/x = log(x) + C1, and with (f/x)**5 added, which
        // hardly counts far away.
        let line = sub(&c, &sub(&c, &m2(&c, &x, &slope), &f), &x);
        let (part, end) = (
            div(&c, &f, &x),
            a2(&c, &log(&c, &x).unwrap(), &c.symbol("C1")),
        );
        let more = a2(&c, &part, &powi(&c, &part, 5));
        for (value, right) in [(part, 1), (more, 0)] {
            let solutions = vec![relation(value, end.clone())];
            let kept = without_false(&c, &line, &f, solutions).solutions;
            assert_eq!(kept.len(), right);
        }
        // No function at all, next to one.
        let infinite = m2(&c, &c.special(crate::expr::Special::ComplexInfinity), &x);
        let both = vec![
            relation(f.clone(), infinite),
            relation(f.clone(), m2(&c, &c.symbol("C1"), &x)),
        ];
        let straight = sub(&c, &m2(&c, &x, &slope), &f);
        assert_eq!(without_false(&c, &straight, &f, both).solutions.len(), 1);
        // Right for negative values of a parameter only.
        let a = c.symbol("a");
        let root = sqrt(&c, &powi(&c, &a, 2));
        let equation = sub(&c, &slope, &m2(&c, &root, &f));
        let power = exp(&c, &neg(&c, &m2(&c, &a, &x))).unwrap();
        let one = relation(f.clone(), power);
        assert_eq!(
            without_false(&c, &equation, &f, vec![one]).solutions.len(),
            1
        );
    }

    #[test]
    fn long_solutions_are_checked_by_their_values() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let f = c
            .apply(
                &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
                std::slice::from_ref(&x),
            )
            .unwrap();
        // f'' = 4*f
        let second = crate::ode::util::diffn(&c, &f, &x, 2).unwrap();
        let equation = sub(&c, &second, &m2(&c, &int(&c, 4), &f));
        for (rate, verdict) in [(2, Verdict::Holds), (3, Verdict::False)] {
            let terms = (1..150)
                .map(|k| {
                    let power = exp(&c, &m2(&c, &int(&c, rate), &x)).unwrap();
                    m2(&c, &pow(&c, &c.symbol("C1"), &int(&c, k)), &power)
                })
                .collect();
            let long = add(&c, terms);
            assert!(jets::is_long(&c, &long));
            let solution = crate::ode::util::eq(&c, &f, &long).unwrap();
            assert_eq!(judge(&c, &equation, &f, &solution), verdict);
        }
    }

    #[test]
    fn values_that_can_be_equal() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let a = c.symbol("a");
        let root = sqrt(&c, &powi(&c, &a, 2));
        // Equal for a > 0.
        assert!(!never_equal(&c, &root, &a));
        assert!(!never_equal(&c, &a, &a));
        assert!(never_equal(&c, &a, &c.zero()));
        assert!(never_equal(&c, &c.one(), &c.zero()));
        // sin(a)**2 + cos(a)**2 - 1, a zero that only its value shows
        let [sine, cosine] = [Func::Sin, Func::Cos].map(|f| c.func_(f, vec![a.clone()]));
        let squares = a2(&c, &powi(&c, &sine, 2), &powi(&c, &cosine, 2));
        let hidden = sub(&c, &squares, &c.one());
        assert!(!never_equal(&c, &hidden, &c.zero()));
        assert!(seems_zero(&c, &hidden) && seems_zero(&c, &c.zero()));
        assert!(!seems_zero(&c, &squares) && !seems_zero(&c, &a));
    }
}

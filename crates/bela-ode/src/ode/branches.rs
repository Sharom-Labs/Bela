//! Solutions of an equation with roots, logarithms, or inverse functions of
//! the unknown function. Squaring and inverting keep all solutions but can add
//! some that hold on another branch only.
use num_complex::Complex64;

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
const CONSTANTS: [[(i64, i64); 2]; 4] = [
    // re, im, both in tenths
    [(23, 0), (7, 0)],
    [(-17, 0), (-6, 0)],
    [(6, 9), (-8, 5)],
    [(-41, 0), (35, 0)],
];
/// Values of the independent variable for a power series around zero.
const NEAR: [(i64, i64); 2] = [(1, 1000), (-1, 1000)];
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

/// `solutions` without the explicit ones for which `equation` is not zero at
/// any point. One that holds for some values of its constants or on a part of
/// the line is kept, and so is one that can't be decided.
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
    for s in solutions {
        if plain {
            let explicit = is_eq(&s) && lhs(&s) == *func;
            let work = if inverted(func, &s, several) {
                INVERTED
            } else {
                PLAIN
            };
            let false_everywhere = explicit && {
                let (refuted, used) = bela_par::work::limited(work, || {
                    residual(c, equation, func, &s)
                        .is_some_and(|e| is_nonzero_number(&e) || never_zero(c, &e, func))
                });
                refuted && used.is_some()
            };
            let _ = crate::build::take_pending_error();
            if !false_everywhere {
                kept.solutions.push(s);
            }
            continue;
        }
        match residual(c, equation, func, &s) {
            Some(e) if is_nonzero_number(&e) => (),
            Some(e)
                if matches!(
                    e.node(),
                    Node::Special(Special::NaN | Special::ComplexInfinity)
                ) =>
            {
                kept.refuted_everywhere = false
            }
            Some(e) if never_zero(c, &e, func) => kept.refuted_everywhere = false,
            _ => kept.solutions.push(s),
        }
        let _ = crate::build::take_pending_error();
    }
    kept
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

fn never_zero(c: &Context, e: &Expr, func: &Expr) -> bool {
    nonzero_at(c, e, func, &POINTS, 1e-7, REFUTED)
}

/// A point in each of the intervals between the real zeros of what `e` has
/// below roots and logarithms, when these are polynomials in `x`: a branch
/// changes only there.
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
    points.extend(
        ordered
            .windows(2)
            .map(|w| c.div_(&c.add2_(&w[0], &w[1]), &c.int(2))),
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
    let x = &func.args()[0];
    let mut others: Vec<Expr> = free(c, e).into_iter().filter(|s| s != x).collect();
    crate::order::ordered(&mut others);
    let terms = c.make_add_args(e);
    let mut refuted = 0;
    for sample in CONSTANTS {
        let mut at = crate::hash::ExprMap::default();
        for (i, s) in others.iter().enumerate() {
            let known = crate::assume::facts(s);
            let (re, im) = sample[i % 2];
            let re = re + 11 * (i / 2) as i64;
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
        let mut places: Vec<Expr> = points.iter().map(|&(p, q)| rat(c, p, q)).collect();
        if enough > 1 {
            places.extend(between_breaks(c, &c.xreplace_one(e, &at), x));
        }
        for place in places {
            let mut at = at.clone();
            at.insert(x.clone(), place);
            if c.xreplace_one(e, &at).is_zero() {
                return false;
            }
            let value = |e: &Expr| -> Option<Complex64> {
                let e = c.xreplace_one(e, &at);
                let z = crate::numeric::complex_value_evalf_bounded(c, &e, 64);
                let failed = crate::build::take_pending_error().is_some();
                z.filter(|z| !failed && z.re.is_finite() && z.im.is_finite())
            };
            let Some(parts) = terms.iter().map(value).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let size: f64 = parts.iter().map(|z| z.norm()).sum();
            if parts.iter().sum::<Complex64>().norm() <= tolerance * size.max(1e-3) {
                return false;
            }
            refuted += 1;
        }
    }
    refuted >= enough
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
    }
}

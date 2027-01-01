//! Equations of the first order that the methods of `classify_ode` don't solve,
//! or only as a power series, or not within a reasonable time.
use std::cell::Cell;

#[allow(unused_imports)]
use crate::prelude::*;

use super::dsolve::meeting;
use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr};

/// The work after which the other methods get their turn. If they fail, the
/// first one goes on.
const PATIENCE: u64 = 8_000_000;
/// The work for the first one then, a few minutes.
const LAST: u64 = 16 * PATIENCE;
/// The work for these methods where a power series answers an initial value
/// problem at once.
const BEFORE_SERIES: u64 = 500_000;

thread_local! {
    /// Whether an equation is being tried with `PATIENCE`: the simpler
    /// equations that it leads to have no turns of their own then.
    static WAITING: Cell<bool> = const { Cell::new(false) };
    /// Whether the methods of this module solved one of the simpler equations.
    static HELPED: Cell<bool> = const { Cell::new(false) };
    /// Whether the solutions are to be fitted to initial conditions, also when
    /// a simpler equation is solved without them.
    static CONDITIONS: Cell<bool> = const { Cell::new(false) };
}

/// Initial conditions are known as long as this lives.
struct Conditions(bool);

impl Conditions {
    fn new(ics: &[(Expr, Expr)]) -> Conditions {
        Conditions(CONDITIONS.replace(CONDITIONS.get() || !ics.is_empty()))
    }
}

impl Drop for Conditions {
    fn drop(&mut self) {
        CONDITIONS.set(self.0);
    }
}

pub(super) fn has_conditions() -> bool {
    CONDITIONS.get()
}

struct Waiting;

impl Waiting {
    fn new() -> Waiting {
        WAITING.set(true);
        Waiting
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        WAITING.set(false);
    }
}

pub(super) enum Turn {
    /// What the method from `classify_ode` gives, and whether the methods of
    /// this module solved a simpler equation for it.
    Usual(Result<Vec<Expr>>, bool),
    /// The solutions of another method.
    Other(Vec<Expr>),
}

/// The result of `usual`, or that of the other methods if `usual` takes long
/// or gives only a series.
pub(super) fn in_turn(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    ics: &[(Expr, Expr)],
    series: bool,
    usual: impl Fn() -> Result<Vec<Expr>>,
) -> Result<Turn> {
    let _conditions = Conditions::new(ics);
    if !series && WAITING.get() {
        return Ok(Turn::Usual(usual(), false));
    }
    let by_these = Cell::new(false);
    // The simpler equations can have a value where this one has none.
    let usual = || {
        let before = HELPED.replace(false);
        let found = usual();
        let helped = HELPED.get();
        HELPED.set(before || helped);
        by_these.set(helped);
        if helped {
            super::symmetry::defined(c, eq, func, found?)
        } else {
            found
        }
    };
    if !series {
        let result = {
            let _waiting = Waiting::new();
            bela_par::work::limited(PATIENCE, usual)
        };
        bela_core::interrupt::check_work()?;
        if let Some((result, _)) = result {
            return Ok(Turn::Usual(result, by_these.get()));
        }
        let _ = crate::build::take_pending_error();
    }
    let found = if series && !ics.is_empty() {
        let found = bela_par::work::limited(BEFORE_SERIES, || solve(c, eq, func, ics));
        bela_core::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        found.and_then(|(found, _)| found.ok()).flatten()
    } else {
        solve(c, eq, func, ics)?
    };
    let Some(found) = found else {
        let result = bela_par::work::limited(LAST, usual);
        bela_core::interrupt::check_work()?;
        let Some((result, _)) = result else {
            let _ = crate::build::take_pending_error();
            return not_impl("The methods for this equation take too much work.");
        };
        return Ok(Turn::Usual(result, by_these.get()));
    };
    if !series && found.iter().any(has_integral) {
        // The first one can have an answer without.
        let result = {
            let _waiting = Waiting::new();
            bela_par::work::limited(2 * PATIENCE, usual)
        };
        bela_core::interrupt::check_work()?;
        if let Some((result @ Ok(_), _)) = result {
            return Ok(Turn::Usual(result, by_these.get()));
        }
        let _ = crate::build::take_pending_error();
    }
    Ok(Turn::Other(found))
}

/// The methods for equations that nothing else solves.
pub(super) fn solve(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    ics: &[(Expr, Expr)],
) -> Result<Option<Vec<Expr>>> {
    let _conditions = Conditions::new(ics);
    let k = super::problem::numbered_symbols(
        c,
        "C",
        1,
        &super::problem::constant_exclusions(c, std::slice::from_ref(eq)),
        1,
    );
    let found = super::symmetry::solve(c, eq, func, &k[0]);
    let failed = crate::build::take_pending_error().is_some();
    bela_core::interrupt::check_work()?;
    let found = found.ok().filter(|_| !failed).unwrap_or_default();
    if !found.is_empty() {
        HELPED.set(true);
    }
    if ics.is_empty() {
        return Ok((!found.is_empty()).then_some(found));
    }
    let found = meeting(c, eq, func, &k, found, ics).unwrap_or_default();
    let found: Vec<Expr> = found
        .into_iter()
        .filter(|s| ics.iter().all(|known| fits_near(c, eq, func, s, known)))
        .collect();
    Ok((!found.is_empty()).then_some(found))
}

/// Solutions that meet the initial conditions, or the power series if an
/// equation with several slopes at the point has one that none of them has, or
/// if they are long and written with imaginary numbers.
pub(super) fn covering(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    ics: &[(Expr, Expr)],
    found: Vec<Expr>,
    series: impl FnOnce() -> Option<Vec<Expr>>,
) -> Vec<Expr> {
    /// The length up to which a solution may have imaginary numbers.
    const SHORT: usize = 500;
    let [(at, value)] = ics else {
        return found;
    };
    if !is_applied_undef(at) || at.args().len() != 1 {
        return found;
    }
    let slopes = slopes(c, eq, func, &at.args()[0], value).unwrap_or_default();
    let several = slopes.len() > 1;
    let covered = |solutions: &[Expr]| {
        let has: Vec<f64> = solutions
            .iter()
            .filter_map(|s| slope_at(c, func, s, &at.args()[0]))
            .collect();
        let known = |p: &&f64| has.iter().any(|q| (*p - q).abs() <= 1e-9 * (1.0 + p.abs()));
        slopes.iter().filter(known).count()
    };
    let long = |s: &Expr| has(s, &c.imaginary_unit()) && sstr(s).len() > SHORT;
    let now = covered(&found);
    if !found.iter().any(long) && (!several || now == slopes.len()) {
        return found;
    }
    match series() {
        Some(series) if covered(&series) >= now => series,
        _ => found,
    }
}

fn real_number(c: &Context, e: &Expr) -> Option<f64> {
    let z = crate::numeric::complex_value_evalf_bounded(c, e, 64);
    let failed = crate::build::take_pending_error().is_some();
    z.filter(|z| !failed && z.re.is_finite() && z.im.abs() <= 1e-12 * (1.0 + z.re.abs()))
        .map(|z| z.re)
}

/// The slope of an explicit solution at `point`.
fn slope_at(c: &Context, func: &Expr, solution: &Expr, point: &Expr) -> Option<f64> {
    let value = c.remove_o(&rhs(solution));
    if lhs(solution) != *func || has(&value, func) {
        return None;
    }
    let x = &func.args()[0];
    let slope = diff(c, &value, x).ok()?;
    real_number(c, &subs(c, &slope, x, point).ok()?)
}

/// The real slopes that the equation allows at `f(point) = value`.
fn slopes(c: &Context, eq: &Expr, func: &Expr, point: &Expr, value: &Expr) -> Option<Vec<f64>> {
    let x = &func.args()[0];
    let p = dummy(c, "p");
    let whole = if is_eq(eq) {
        sub(c, &lhs(eq), &rhs(eq))
    } else {
        eq.clone()
    };
    let there = subs(c, &whole, &diff(c, func, x).ok()?, &p).ok()?;
    let there = subs(c, &subs(c, &there, func, value).ok()?, x, point).ok()?;
    let flags = super::branches::unchecked(eq, func);
    let roots = solve_list(c, &there, &p, flags);
    let _ = crate::build::take_pending_error();
    let mut out: Vec<f64> = vec![];
    for root in roots.ok()? {
        // Another branch of a root can have given it.
        let left = subs(c, &there, &p, &root).ok()?;
        let Some(slope) = real_number(c, &root) else {
            continue;
        };
        let holds = real_number(c, &left).is_some_and(|left| left.abs() <= 1e-9);
        if holds
            && !out
                .iter()
                .any(|q| (slope - q).abs() <= 1e-9 * (1.0 + q.abs()))
        {
            out.push(slope);
        }
    }
    Some(out)
}

/// Whether a solution fits on at least one side of the point of the condition
/// `f(x0) = value`: with a root it can belong to another branch there.
pub(super) fn fits_near(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    solution: &Expr,
    (at, value): &(Expr, Expr),
) -> bool {
    if at.args().len() != 1 || !is_eq(solution) {
        return true;
    }
    if lhs(solution) != *func || has(&rhs(solution), func) {
        return !super::branches::slope_fails(c, eq, func, solution, &at.args()[0], value);
    }
    [1, -1].iter().any(|&side| {
        let near = a2(c, &at.args()[0], &rat(c, side, 1000));
        !super::branches::fails_at(c, eq, func, solution, &near)
    })
}

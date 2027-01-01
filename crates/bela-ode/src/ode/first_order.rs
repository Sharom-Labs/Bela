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
/// The work for these methods where a power series answers an initial value
/// problem at once.
const BEFORE_SERIES: u64 = 500_000;

thread_local! {
    /// Whether an equation is being tried with `PATIENCE`: the simpler
    /// equations that it leads to have no turns of their own then.
    static WAITING: Cell<bool> = const { Cell::new(false) };
    /// Whether the methods of this module solved one of the simpler equations.
    static HELPED: Cell<bool> = const { Cell::new(false) };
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
    /// What the method from `classify_ode` gives.
    Usual(Result<Vec<Expr>>),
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
    if !series && WAITING.get() {
        return Ok(Turn::Usual(usual()));
    }
    // The simpler equations can have a value where this one has none.
    let usual = || {
        let before = HELPED.replace(false);
        let found = usual();
        let helped = HELPED.get();
        HELPED.set(before || helped);
        if helped {
            super::symmetry::defined(c, eq, func, found?)
        } else {
            found
        }
    };
    if !series {
        let (result, used) = {
            let _waiting = Waiting::new();
            bela_par::work::limited(PATIENCE, usual)
        };
        bela_core::interrupt::check_work()?;
        if used.is_some() {
            return Ok(Turn::Usual(result));
        }
        let _ = crate::build::take_pending_error();
    }
    let found = if series && !ics.is_empty() {
        let (found, used) = bela_par::work::limited(BEFORE_SERIES, || solve(c, eq, func, ics));
        bela_core::interrupt::check_work()?;
        let _ = crate::build::take_pending_error();
        found.ok().filter(|_| used.is_some()).flatten()
    } else {
        solve(c, eq, func, ics)?
    };
    let Some(found) = found else {
        return Ok(Turn::Usual(usual()));
    };
    if !series && found.iter().any(has_integral) {
        // The first one can have an answer without.
        let (result, used) = {
            let _waiting = Waiting::new();
            bela_par::work::limited(2 * PATIENCE, usual)
        };
        bela_core::interrupt::check_work()?;
        if used.is_some() && result.is_ok() {
            return Ok(Turn::Usual(result));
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

//! The parts of a system of polynomials with infinitely many solutions. The
//! solution of `x*y = x*z = 0` for some of the unknowns in terms of the others
//! gives `y = z = 0`, and says nothing about `x = 0`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::groebner_basis::MonomOrder;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::super::Sol;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// How many systems are looked at.
const SYSTEMS: usize = 200;

/// The distinct factors of `e` that have one of `symbols`. What has only
/// parameters is not zero.
fn factors(c: &Context, e: &Expr, symbols: &[Expr]) -> Result<Vec<Expr>> {
    Ok(c.factor_list(e, &[])?
        .1
        .into_iter()
        .map(|(f, _)| f)
        .filter(|f| symbols.iter().any(|s| crate::util::has(f, s)))
        .collect())
}

/// Systems that together have the solutions of `system`, each with one
/// factor of every polynomial, also of those of a Groebner basis.
pub(super) fn split(c: &Context, system: &[Expr], symbols: &[Expr]) -> Result<Vec<Vec<Expr>>> {
    let mut done: Vec<Vec<Expr>> = vec![];
    let mut open = vec![system.to_vec()];
    let mut count = 0;
    while let Some(system) = open.pop() {
        crate::interrupt::check_work()?;
        count += 1;
        if count > SYSTEMS {
            return Err(Error::NotImplemented(
                "the system has too many components".into(),
            ));
        }
        let mut next: Vec<Expr> = vec![];
        let mut choice = None;
        for e in &system {
            let factors = factors(c, e, symbols)?;
            match factors.as_slice() {
                [] if e.is_zero() => {}
                [f] => {
                    if !next.contains(f) {
                        next.push(f.clone());
                    }
                }
                // A nonzero constant.
                [] => {
                    next = vec![c.one()];
                    choice = None;
                    break;
                }
                _ if factors.iter().any(|f| system.contains(f)) => {}
                _ => {
                    if choice.is_none() {
                        choice = Some(factors);
                    } else {
                        next.push(e.clone());
                    }
                }
            }
        }
        if next == [c.one()] {
            continue;
        }
        if choice.is_none() {
            let basis = match c.groebner_basis(&next, symbols, MonomOrder::Grevlex) {
                Ok(basis) => basis,
                Err(Error::Polynomial(_)) => vec![],
                Err(e) => return Err(e),
            };
            for p in basis {
                let factors = factors(c, &c.poly_as_expr(&p), symbols)?;
                if factors.is_empty() {
                    next.clear();
                    break;
                }
                if factors.len() > 1 && !factors.iter().any(|f| next.contains(f)) {
                    choice = Some(factors);
                    break;
                }
            }
            if next.is_empty() {
                continue;
            }
        }
        match choice {
            None => {
                if !done.contains(&next) {
                    done.push(next);
                }
            }
            Some(factors) => {
                for f in factors.into_iter().rev() {
                    let mut part = next.clone();
                    part.push(f);
                    open.push(part);
                }
            }
        }
    }
    Ok(done)
}

/// Whether `special` is `general` for some values of the unknowns that
/// `general` leaves free.
pub(super) fn covers(c: &Context, general: &Sol, special: &Sol) -> Result<bool> {
    for (symbol, value) in general {
        let there = special
            .iter()
            .find(|(s, _)| s == symbol)
            .map_or(symbol, |(_, v)| v);
        let difference = c.sub(there, &c.subs_dict(value, special)?)?;
        let zero = difference.is_zero()
            || !crate::util::has_where(&difference, crate::checksol::is_illegal)
                && c.simplified(&difference)?.is_zero();
        if !zero {
            return Ok(false);
        }
    }
    Ok(true)
}

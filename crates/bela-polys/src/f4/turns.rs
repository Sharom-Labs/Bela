//! F4 over the rational numbers and Buchberger's algorithm in turns.
//!
//! Which of the two is faster depends on the coefficients that turn up, and
//! either can take a thousand times as long as the other. So F4 counts what it
//! does ([`charge`], [`long`]) and now and then lets Buchberger's algorithm go
//! on for a share of that. If that one finishes first, F4 ends with an error and
//! [`against`] gives the other basis, which is the same: it is unique.
//!
//! The work is counted and not timed, so the turns are the same on every
//! machine, and a caller's limit ([`bela_par::work`]) pays for both.

use std::cell::{Cell, RefCell};

use num_bigint::BigInt;
use num_rational::BigRational;

use crate::domain::{PResult, PolyError, within_work};
use crate::groebnertools::Completion;
use crate::rings::SPoly;

/// About the nanoseconds that a unit of work of Buchberger's algorithm takes,
/// for coefficients of so many bits at most. Measured: 200 to 400 up to 1,400
/// bits, 100 with 3,000 bits, and 40 to 70 with 5,000 to 10,000 bits, where
/// most units are parts of long products.
fn unit(bits: u64) -> u64 {
    (300_000 / bits.max(1)).clamp(50, 300)
}

/// The first turn comes after so many nanoseconds of F4.
const FIRST: u64 = 5_000_000;

struct Turns {
    other: Completion,
    /// The work of F4 and of the other one, in nanoseconds.
    spent: u64,
    used: u64,
    /// F4's work between the last turn and the next one.
    interval: u64,
    basis: Option<Vec<SPoly>>,
}

thread_local! {
    static TURNS: RefCell<Option<Turns>> = const { RefCell::new(None) };
    /// F4's work until the next turn.
    static LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
}

/// Count work of F4, about so many nanoseconds.
#[inline]
pub(super) fn charge(nanoseconds: usize) -> PResult<()> {
    match LEFT.get().checked_sub(nanoseconds as u64) {
        Some(left) => {
            LEFT.set(left);
            Ok(())
        }
        None => turn(),
    }
}

/// [`charge`] before arithmetic with long integers, which counts for a
/// caller's limit too: fail if that or the user ends the work.
pub(super) fn long(nanoseconds: usize) -> PResult<()> {
    charge(nanoseconds)?;
    bela_par::work::charge(nanoseconds / 300);
    // Steps that take long are too few to ask the host only now and then.
    if nanoseconds > 1_000_000 {
        bela_par::work::stop_now();
    }
    within_work()
}

/// The work of finding a number from its residues modulo so many primes.
pub(super) fn combining(primes: usize) -> usize {
    200 + primes * primes
}

/// The fraction with the residue `x` modulo the product of so many primes, if
/// there is one, by the Euclidean algorithm.
pub(super) fn reconstruct(
    x: &BigInt,
    modulus: &BigInt,
    primes: usize,
) -> PResult<Option<BigRational>> {
    long(9 * primes * (60 + 2 * primes))?;
    let q = crate::zmod::ratrecon_while(x, modulus, || !bela_par::work::stop());
    within_work()?;
    Ok(q)
}

/// What the other one may use in all once F4 has used so much: a half, and a
/// quarter of what goes beyond a second.
fn share(spent: u64) -> u64 {
    spent / 4 + spent.min(1_000_000_000) / 4
}

#[cold]
#[inline(never)]
fn turn() -> PResult<()> {
    let Some(mut turns) = TURNS.take() else {
        LEFT.set(u64::MAX);
        return Ok(());
    };
    turns.spent += turns.interval;
    let unit = unit(turns.other.longest());
    let budget = share(turns.spent).saturating_sub(turns.used) / unit;
    let (basis, used) = bela_par::work::limited(budget, || turns.other.go_on());
    turns.used += budget * unit;
    turns.interval = (turns.spent / 4).max(FIRST);
    LEFT.set(turns.interval);
    let result = match (basis, used) {
        (Ok(basis), Some(_)) => {
            turns.basis = Some(basis);
            Err(PolyError::NotImplemented(
                "another algorithm was faster".into(),
            ))
        }
        (Err(e), Some(_)) => Err(e),
        // The user or a caller's limit may have ended the turn.
        (_, None) => {
            bela_par::work::stop_now();
            within_work()
        }
    };
    TURNS.set(Some(turns));
    result
}

/// What `f4` gives, or the basis that `other` finds in its turns meanwhile, or
/// without them if `f4` gives nothing.
pub(super) fn against(
    other: Completion,
    f4: impl FnOnce() -> PResult<Option<Vec<SPoly>>>,
) -> PResult<Vec<SPoly>> {
    struct End;
    impl Drop for End {
        fn drop(&mut self) {
            TURNS.set(None);
            LEFT.set(u64::MAX);
        }
    }
    let _end = End;
    TURNS.set(Some(Turns {
        other,
        spent: 0,
        used: 0,
        interval: FIRST,
        basis: None,
    }));
    LEFT.set(FIRST);
    let result = f4();
    let mut turns = TURNS.take().expect("only a turn takes them");
    LEFT.set(u64::MAX);
    if let Some(basis) = turns.basis {
        return Ok(basis);
    }
    match result? {
        Some(basis) => Ok(basis),
        None => turns.other.go_on(),
    }
}

//! The side of a branch cut that a rounded argument is on.
//!
//! An elliptic integral has cuts at complex amplitudes where no part is 0. An
//! amplitude that is exactly on one is rounded to either side of it, and two
//! precisions that happen to choose the same side agree in all digits. So the
//! integral is also computed around the amplitude, at the distance of its
//! rounding error.

use super::*;
use bela_mp::special as sp;
use kernel::build::evalf::numeric_bridge::{from_num, to_num};

/// The least precision that is tried, and how often it is doubled.
const LEAST: i64 = 64;
const DOUBLINGS: u32 = 4;
/// Bits by which the argument is moved beyond its last one.
const SPREAD: i64 = 4;

type Key = (Func, Vec<Expr>);

#[derive(Default)]
struct Sides {
    /// The precision that tells the side, `None` if none does.
    known: std::collections::HashMap<Key, Option<i64>>,
    /// Whether a function with an unknown side was evaluated.
    met: bool,
}

thread_local! {
    static SIDES: std::cell::RefCell<Sides> = std::cell::RefCell::default();
}

/// Forget the sides found in a measurement.
pub(super) fn clear() {
    SIDES.take();
}

/// Whether the measurement in progress met a function on an unknown side.
pub(super) fn met_unknown() -> bool {
    SIDES.with_borrow(|sides| sides.met)
}

/// The incomplete elliptic integral `f`, and the position of its amplitude.
fn incomplete(f: Func, args: &[Expr]) -> Option<usize> {
    match (f, args.len()) {
        (Func::EllipticF | Func::EllipticE, 2) => Some(0),
        (Func::EllipticPi, 3) => Some(1),
        _ => None,
    }
}

impl Evaluator<'_> {
    /// The precision from which on the arguments are on one side of every cut.
    /// `Some(None)` if there is none, and `None` if there is no question.
    pub(super) fn side_precision(self, f: Func, args: &[Expr]) -> Option<Option<i64>> {
        let at = incomplete(f, args)?;
        let key = (f, args.to_vec());
        let known = SIDES.with_borrow(|sides| sides.known.get(&key).copied());
        let precision = known.unwrap_or_else(|| {
            // At the end of a strip the side is a convention.
            let precision = if self.ends_strip(&args[at]) {
                Some(0)
            } else {
                (0..=DOUBLINGS)
                    .map(|i| LEAST << i)
                    .find(|&prec| self.on_one_side(f, args, at, prec) != Some(false))
                    .map(|prec| if prec == LEAST { 0 } else { prec })
            };
            SIDES.with_borrow_mut(|sides| sides.known.insert(key, precision));
            precision
        });
        if precision.is_none() {
            SIDES.with_borrow_mut(|sides| sides.met = true);
        }
        Some(precision)
    }

    /// Whether the values around the argument at `at` are close to each other.
    fn on_one_side(self, f: Func, args: &[Expr], at: usize, prec: i64) -> Option<bool> {
        self.quietly(|| {
            let numbers = args
                .iter()
                .map(|x| self.to_mpmath(x, prec, true))
                .collect::<Option<Vec<_>>>()?;
            if numbers.iter().all(|x| matches!(x, MpNum::R(_))) {
                return Some(true);
            }
            let (re, im) = match &numbers[at] {
                MpNum::R(re) => (re.clone(), Mpf::zero()),
                MpNum::C(z) => z.clone(),
            };
            let size = fastlog(Some(&re)).max(fastlog(Some(&im)));
            let step = mp::mpf_shift(&Mpf::one(), size - prec + SPREAD);
            // A part that is exactly 0 isn't rounded.
            let moved = |x: &Mpf, times: i64| {
                if x.is_zero() {
                    return x.clone();
                }
                mp::mpf_add(x, &mp::mpf_mul_int(&step, times, prec, RND), 2 * prec, RND)
            };
            // A line through the middle leaves one of these on each side.
            let mut values = [(4, 1), (-3, 3), (-1, -4)].into_iter().map(|(a, b)| {
                let mut numbers = numbers.clone();
                numbers[at] = MpNum::C((moved(&re, a), moved(&im, b)));
                let mut numbers = numbers.into_iter().map(to_num);
                let mut next = || numbers.next().expect("an argument");
                let value = match f {
                    Func::EllipticF => sp::ellipf(&next(), &next(), prec),
                    Func::EllipticE => sp::ellipe(Some(&next()), &next(), prec),
                    _ => sp::ellippi(&next(), Some(&next()), &next(), prec),
                };
                match from_num(value.ok()?) {
                    MpNum::R(re) => Some((re, Mpf::zero())),
                    MpNum::C(z) => Some(z),
                }
            });
            let first = values.next()??;
            let scale = fastlog(Some(&first.0)).max(fastlog(Some(&first.1)));
            for value in values {
                let value = value?;
                let far = |a: &Mpf, b: &Mpf| {
                    let difference = mp::mpf_sub(a, b, prec, RND);
                    // At a branch point a small change has a larger effect.
                    !difference.is_zero() && fastlog(Some(&difference)) > scale.clone() - prec / 4
                };
                if far(&first.0, &value.0) || far(&first.1, &value.1) {
                    return Some(false);
                }
            }
            Some(true)
        })
    }
}

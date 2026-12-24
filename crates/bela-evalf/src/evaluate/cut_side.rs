//! The side of a branch cut that a rounded argument is on.
//!
//! An elliptic integral has cuts at complex amplitudes where no part is 0. An
//! amplitude that is exactly on one is rounded to either side of it, and two
//! precisions that happen to choose the same side agree in all digits. So the
//! distance from the cuts is compared with the rounding error.

use super::*;

/// The least precision that is tried, and how often it is doubled.
const LEAST: i64 = 64;
const DOUBLINGS: u32 = 4;
/// Bits by which the error is taken to be larger than the last one.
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
            // Exactly on a cut the side is a convention.
            let parameters: Vec<&Expr> = (0..args.len())
                .filter(|i| *i != at)
                .map(|i| &args[i])
                .collect();
            let precision = if self.elliptic_amplitude(&args[at], &parameters).is_some() {
                Some(0)
            } else {
                (0..=DOUBLINGS)
                    .map(|i| LEAST << i)
                    .take_while(|&prec| !kernel::build::evalf::past_precision_ceiling(prec))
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

    /// Whether the rounded arguments are on one side of every cut: whether
    /// `1 - p*sin(z)**2` is away from the negative real axis, by more than its
    /// error, for the parameters `p`.
    fn on_one_side(self, f: Func, args: &[Expr], at: usize, prec: i64) -> Option<bool> {
        self.quietly(|| {
            let numbers = args
                .iter()
                .map(|x| self.to_mpmath(x, prec, true))
                .collect::<Option<Vec<_>>>()?;
            if numbers.iter().all(|x| matches!(x, MpNum::R(_))) {
                return Some(true);
            }
            let numbers: Vec<_> = numbers
                .into_iter()
                .map(|x| match x {
                    MpNum::R(re) => (re, Mpf::zero()),
                    MpNum::C(z) => z,
                })
                .collect();
            let size = |z: &(Mpf, Mpf)| fastlog(Some(&z.0)).max(fastlog(Some(&z.1)));
            let z = &numbers[at];
            let work = prec + 10;
            let sine = mc::mpc_sin(z, work, RND);
            let square = mc::mpc_mul(&sine, &sine, work, RND);
            let slope = mc::mpc_sin(&mc::mpc_add(z, z, work, RND), work, RND);
            for (i, p) in numbers.iter().enumerate().filter(|(i, _)| *i != at) {
                if z.1.is_zero() && p.1.is_zero() {
                    // On the real line the value is a convention, too.
                    continue;
                }
                let product = mc::mpc_mul(p, &square, work, RND);
                // That of the parameter, and that of the amplitude.
                let error = size(&product).max(size(p) + size(&slope) + size(z)) - prec + SPREAD;
                if fastlog(Some(&product.1)) > error {
                    continue;
                }
                let past = mp::mpf_sub(&product.0, &Mpf::one(), work, RND);
                let far = fastlog(Some(&past));
                // At a branch point the two sides meet, but not at a pole.
                let pole = f == Func::EllipticPi && i == 0;
                let near = if pole {
                    error
                } else {
                    size(&product).max(0.into()) - prec / 2
                };
                if far <= near {
                    if pole {
                        return Some(false);
                    }
                } else if past.sign == 0 {
                    return Some(false);
                }
            }
            Some(true)
        })
    }
}

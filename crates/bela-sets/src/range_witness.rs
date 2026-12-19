//! A quick proof that `bool(Range)` cannot tell whether a symbolic range
//! is null, before the assumption system is asked.
//!
//! `Range.__bool__` asks `is_eq(start, stop)` assuming the endpoints are
//! finite, which on an undecided pair runs the SAT solver for a dozen
//! nested queries (milliseconds). When the endpoints are rational
//! functions of ordinary symbols, two values of the symbols, each
//! allowed by every assumption of each symbol, one making the endpoints
//! equal and one making them differ (both finite), show that neither
//! answer follows from the assumptions: the sound comparison is then
//! undecided, so the full query is not needed.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use crate::assume::Fact;
use crate::expr::{Expr, Node};

/// The values tried for each symbol, in order.
const CANDIDATES: [(i64, i64); 8] = [
    (0, 1),
    (1, 1),
    (-1, 1),
    (2, 1),
    (-2, 1),
    (3, 1),
    (1, 2),
    (-1, 2),
];

/// At most this many symbols, and this many value combinations.
const MAX_SYMBOLS: usize = 4;
const MAX_TRIALS: usize = 512;

/// The exact value of `e` with `syms[i] = vals[i]`; `None` for a node
/// outside rational functions of the symbols, or a division by zero.
fn eval(e: &Expr, syms: &[Expr], vals: &[BigRational]) -> Option<BigRational> {
    match e.node() {
        Node::Number(n) => n.to_big_rational(),
        Node::Symbol(_) => syms.iter().position(|s| s == e).map(|i| vals[i].clone()),
        Node::Add(a) => a.iter().try_fold(BigRational::zero(), |acc, t| {
            Some(acc + eval(t, syms, vals)?)
        }),
        Node::Mul(a) => a.iter().try_fold(BigRational::one(), |acc, t| {
            Some(acc * eval(t, syms, vals)?)
        }),
        Node::Pow([b, x]) => {
            let Node::Number(crate::number::Number::Integer(n)) = x.node() else {
                return None;
            };
            let n: i32 = n.to_big().try_into().ok()?;
            let b = eval(b, syms, vals)?;
            if n < 0 && b.is_zero() {
                return None;
            }
            Some(num_traits::pow::Pow::pow(b, n))
        }
        _ => None,
    }
}

/// The ordinary symbols of `e` (appended to `out`), or `None` if `e`
/// holds anything but numbers, such symbols, sums, products and integer
/// powers.
fn symbols(e: &Expr, out: &mut Vec<Expr>) -> Option<()> {
    match e.node() {
        Node::Number(n) => n.to_big_rational().map(|_| ()),
        Node::Symbol(s) => {
            if s.is_wild()
                || s.is_wild_function()
                || s.subclass().is_some()
                || !s.custom_assumptions().is_empty()
            {
                return None;
            }
            if !out.contains(e) {
                out.push(e.clone());
            }
            Some(())
        }
        Node::Add(a) | Node::Mul(a) => a.iter().try_for_each(|t| symbols(t, out)),
        Node::Pow([b, x]) => {
            matches!(x.node(), Node::Number(crate::number::Number::Integer(_))).then_some(())?;
            symbols(b, out)
        }
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RangeWitnessContext {
    /// Whether values of the symbols allowed by their assumptions make
    /// `start` and `stop` both equal and unequal (see the module).
    #[doc(hidden)]
    fn range_null_undecidable(&self, start: &Expr, stop: &Expr) -> bool;
}

impl RangeWitnessContext for crate::Context {
    #[doc(hidden)]
    fn range_null_undecidable(&self, start: &Expr, stop: &Expr) -> bool {
        crate::install();
        let mut syms = vec![];
        if symbols(start, &mut syms).is_none()
            || symbols(stop, &mut syms).is_none()
            || syms.is_empty()
            || syms.len() > MAX_SYMBOLS
        {
            return false;
        }
        let candidates: Vec<(Expr, BigRational)> = CANDIDATES
            .iter()
            .filter_map(|&(p, q)| {
                let e = self.rational(p, q).ok()?;
                Some((e, BigRational::new(BigInt::from(p), BigInt::from(q))))
            })
            .collect();
        // The values each symbol's assumptions allow: every fact the
        // symbol has, the value has alike.
        let allowed: Vec<Vec<BigRational>> = syms
            .iter()
            .map(|s| {
                let known: Vec<(Fact, bool)> = Fact::ALL
                    .iter()
                    .filter_map(|&f| crate::assume::ask(s, f).map(|v| (f, v)))
                    .collect();
                candidates
                    .iter()
                    .filter(|(e, _)| {
                        known
                            .iter()
                            .all(|&(f, v)| crate::assume::ask(e, f) == Some(v))
                    })
                    .map(|(_, v)| v.clone())
                    .collect()
            })
            .collect();
        if allowed.iter().any(Vec::is_empty) {
            return false;
        }
        let (mut equal, mut unequal) = (false, false);
        let mut index = vec![0usize; syms.len()];
        for _ in 0..MAX_TRIALS {
            let vals: Vec<BigRational> = index
                .iter()
                .zip(&allowed)
                .map(|(&i, a)| a[i].clone())
                .collect();
            if let (Some(a), Some(b)) = (eval(start, &syms, &vals), eval(stop, &syms, &vals)) {
                if a == b {
                    equal = true;
                } else {
                    unequal = true;
                }
                if equal && unequal {
                    return true;
                }
            }
            // the next combination
            let mut k = 0;
            loop {
                if k == index.len() {
                    return false;
                }
                index[k] += 1;
                if index[k] < allowed[k].len() {
                    break;
                }
                index[k] = 0;
                k += 1;
            }
        }
        false
    }
}

//! A cheap rejection for `trig_split`, run before its `Factors` work.
//!
//! `trig_split(a, b)` divides out the common factors (`Factors.normal`) and
//! then succeeds only when each quotient is a coefficient times at most two
//! factors, each a `cos`, a `sin` or a square root, with at least one `cos`
//! or `sin` on each side (`pow_cos_sin` must give `c` or `s` for both).
//!
//! The quotients' factors come from `Factors(a)` and `Factors(b)`, whose
//! keys are the bases (`as_base_exp`) of the terms' top-level factors, and
//! neither products nor powers create a `cos` or `sin`. Two consequences,
//! each enough to reject the pair:
//!
//! - a side with no `cos` or `sin` reachable through products and powers'
//!   bases has no `cos` or `sin` in its quotient;
//! - a factor of `a` whose base is not a base of any factor of `b` stays in
//!   `a`'s quotient as it is (its key has no partner, and distinct
//!   non-numeric bases don't merge in a product). So when `a` has a factor
//!   with an unpartnered base that is neither a bare `cos` or `sin` nor a
//!   square root, or more than two such factors, `pow_cos_sin` fails.
//!
//! The rejection is taken only when the `Factors` work couldn't raise
//! either: every top-level exponent is a rational number (`Factors.normal`
//! compares exponent differences with `> 0`, which raises for `nan` and
//! `zoo`, and `Factors(dict)` rejects the value of `I**0.5`, say). Terms
//! with instances of user classes or noncommutative factors are left to
//! the full computation.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::Number;

/// No instance of a user class and only commutative factors at the top.
fn plain(e: &Expr) -> bool {
    factors(e)
        .iter()
        .all(|t| !matches!(t.node(), Node::Opaque(..)) && crate::assume::commutes(t))
}

fn factors(e: &Expr) -> &[Expr] {
    match e.node() {
        Node::Mul(args) => args,
        _ => std::slice::from_ref(e),
    }
}

/// The non-numeric base of each top-level factor (`None` for a numeric
/// one), or `None` when two factors share a base (an unevaluated product,
/// whose merged exponents this check doesn't follow).
fn bases(c: &Context, fs: &[Expr]) -> Option<Vec<Option<Expr>>> {
    let mut out: Vec<Option<Expr>> = Vec::with_capacity(fs.len());
    for t in fs {
        let base = match t.node() {
            Node::Number(_) | Node::Special(Special::ImaginaryUnit) => None,
            _ => {
                let (b, _) = c.as_base_exp(t);
                (!matches!(b.node(), Node::Number(_))).then_some(b)
            }
        };
        if let Some(b) = &base
            && out.iter().any(|o| o.as_ref() == Some(b))
        {
            return None;
        }
        out.push(base);
    }
    Some(out)
}

/// Whether the factors of one side whose bases the other side lacks rule
/// out its quotient.
fn unpartnered_fail(fs: &[Expr], own: &[Option<Expr>], other: &[Option<Expr>]) -> bool {
    let half = |x: &Expr| {
        matches!(x.node(), Node::Number(Number::Rational(r))
            if r.numer().is_one() && r.denom().to_i64() == Some(2))
    };
    let mut count = 0;
    for (t, base) in fs.iter().zip(own) {
        let Some(base) = base else { continue };
        if other.iter().any(|o| o.as_ref() == Some(base)) {
            continue;
        }
        count += 1;
        let fits = match t.node() {
            Node::Func(Func::Cos | Func::Sin, _) => true,
            Node::Pow([_, x]) => half(x),
            _ => false,
        };
        if !fits || count > 2 {
            return true;
        }
    }
    false
}

/// A `cos` or `sin` among `e`, its product's factors and its powers' bases,
/// at any depth (an instance of a user class counts, being opaque here).
fn reaches_cos_sin(e: &Expr) -> bool {
    match e.node() {
        Node::Func(Func::Cos | Func::Sin, _) | Node::Opaque(..) => true,
        Node::Mul(args) => args.iter().any(reaches_cos_sin),
        Node::Pow([base, _]) => reaches_cos_sin(base),
        _ => false,
    }
}

/// Every exponent `Factors(e)` takes from `e`'s top-level factors is a
/// rational number: no `exp` factor (its exponent is its argument) and no
/// power with another exponent (products are flattened, as `as_powers_dict`
/// does).
fn rational_exponents(e: &Expr) -> bool {
    match e.node() {
        Node::Mul(args) => args.iter().all(rational_exponents),
        Node::Pow([_, x]) => matches!(
            x.node(),
            Node::Number(Number::Integer(_) | Number::Rational(_))
        ),
        Node::Func(Func::Exp | Func::ExpPolar, _) => false,
        _ => true,
    }
}

#[cfg(test)]
#[path = "trig_split_filter/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuTrigSplitFilterContextInternal {
    /// Whether `trig_split(a, b, two)` is certain to answer `None` without
    /// raising, so that its `Factors` normal form and gcd can be skipped.
    fn trig_split_cannot_match(&self, a: &Expr, b: &Expr) -> bool;
}

impl FuTrigSplitFilterContextInternal for crate::Context {
    fn trig_split_cannot_match(&self, a: &Expr, b: &Expr) -> bool {
        if !plain(a) || !plain(b) || !rational_exponents(a) || !rational_exponents(b) {
            return false;
        }
        if !reaches_cos_sin(a) || !reaches_cos_sin(b) {
            return true;
        }
        let (fa, fb) = (factors(a), factors(b));
        let (ba, bb) = (bases(self, &fa), bases(self, &fb));
        let (Some(ba), Some(bb)) = (ba, bb) else {
            return false;
        };
        unpartnered_fail(&fa, &ba, &bb) || unpartnered_fail(&fb, &bb, &ba)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_9.rs"));

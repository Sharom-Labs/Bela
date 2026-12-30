//! `Basic.compare` within a limited number of steps, for expressions that come
//! from a file: a comparison walks both sides as trees, so that shared parts
//! can make it take exponential time.

use super::*;

/// What a comparison may cost.
pub(super) trait Steps {
    /// Pay for looking at `e` once; false when nothing is left.
    fn take(&mut self, e: &Expr) -> bool;
}

/// The ordinary comparison.
pub(super) struct Unlimited;

impl Steps for Unlimited {
    #[inline(always)]
    fn take(&mut self, _: &Expr) -> bool {
        true
    }
}

struct Limited<'a>(&'a mut u64);

impl Steps for Limited<'_> {
    fn take(&mut self, e: &Expr) -> bool {
        let cost = match e.node() {
            Node::Number(n) => 1 + number_bits(n) / 512,
            Node::Symbol(s) => 1 + (s.name().len() + 16 * s.custom_assumptions().len()) as u64 / 64,
            Node::Str(s) => 1 + s.len() as u64 / 64,
            // Its comparison rewrites the whole expression.
            Node::Compound(crate::Compound::Subs, _) => u64::MAX,
            _ => 1,
        };
        let enough = cost <= *self.0;
        *self.0 = self.0.saturating_sub(cost);
        enough
    }
}

fn number_bits(n: &Number) -> u64 {
    match n {
        Number::Integer(i) => i.bit_length(),
        Number::Rational(r) => r.numer().bit_length() + r.denom().bit_length(),
        Number::Float(f) => f.mpf().man.bits(),
    }
}

/// Whether `args` are in the order that `.args` of their standard sum (or
/// product) has. `None` when `steps` run out before that is known.
pub(crate) fn in_standard_order(args: &[Expr], product: bool, steps: &mut u64) -> Option<bool> {
    let commuting = if product {
        // Noncommutative factors come last, in the order that they have.
        let n = args
            .iter()
            .take_while(|a| crate::assume::commutes(a))
            .count();
        if args[n..].iter().any(crate::assume::commutes) {
            return Some(false);
        }
        &args[..n]
    } else {
        args
    };
    for pair in commuting.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let order = arguments::arg_cmp_in(a, b, &mut Limited(steps));
        if *steps == 0 {
            return None;
        }
        // Different arguments that compare equal keep their stored order.
        if order.then_with(|| a.cmp(b)) == Ordering::Greater {
            return Some(false);
        }
    }
    Some(true)
}

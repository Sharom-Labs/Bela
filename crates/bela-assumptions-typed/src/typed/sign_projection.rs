//! Read-only projection of the sign information on a finite real symbol.
//! Does not admit assumptions or apply a default domain.

use super::{Bound, Part, RealSet};
use num_rational::BigRational;
use bela_core::assume::{Fact, ask, facts};
use bela_core::expr::{Expr, Node};

/// Convert the sign facts of a known-real symbol into a rational-bounded
/// refinement. A nonzero symbol excludes zero but does not pick a side.
/// `None` means no finite-real projection is available; it does not assert
/// that the symbol's domain is empty. This does not project other information
/// such as integrality or parity.
pub fn symbol_sign_refinement(symbol: &Expr) -> Option<RealSet> {
    if !matches!(symbol.node(), Node::Symbol(_)) {
        return None;
    }
    let f = facts(symbol);
    if f.real() != Some(true)
        || ask(symbol, Fact::Polar) == Some(true)
        || ask(symbol, Fact::Commutative) == Some(false)
    {
        return None;
    }
    // A closed fact may exclude a sign even when no single sign is proved.
    const NEG: u8 = 1;
    const ZERO: u8 = 2;
    const POS: u8 = 4;
    let mut signs = NEG | ZERO | POS;
    for (fact, sign) in [(f.negative(), NEG), (f.zero(), ZERO), (f.positive(), POS)] {
        match fact {
            Some(true) => signs &= sign,
            Some(false) => signs &= !sign,
            None => (),
        }
    }
    if signs == 0 {
        return None;
    }
    let z = BigRational::from_integer(0.into());
    let zero_bound = || {
        if signs & ZERO == 0 {
            Bound::Open(z.clone())
        } else {
            Bound::Closed(z.clone())
        }
    };
    let lo = if signs & NEG == 0 {
        zero_bound()
    } else {
        Bound::NegInf
    };
    let hi = if signs & POS == 0 {
        zero_bound()
    } else {
        Bound::PosInf
    };
    let hole = (signs == (NEG | POS)).then_some(z);
    RealSet::new([Part::new(lo, hi, hole)?])
}

#[cfg(test)]
mod tests;

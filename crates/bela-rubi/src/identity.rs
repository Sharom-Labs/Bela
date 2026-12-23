//! Exact counterexamples can reject rational identities, never establish them.
use crate::eval::{int_of, rat_of};
use bela_core::{Expr, Node};
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::HashMap;

/// One finite, exact rational specialization disproves an identity. A zero
/// value, pole, inexact number, radical or unsupported function proves nothing:
/// callers must keep their existing symbolic proof path in all those cases.
pub(crate) fn rational_counterexample(e: &Expr) -> bool {
    if !bela_core::assume::commutes(e) {
        return false;
    }
    fn value(
        e: &Expr,
        symbols: &mut HashMap<Expr, BigRational>,
        cache: &mut HashMap<Expr, BigRational>,
    ) -> Option<BigRational> {
        if let Some(v) = cache.get(e) {
            return Some(v.clone());
        }
        if cache.len() > 4096 {
            return None;
        }
        let result = match e.node() {
            Node::Number(_) => rat_of(e)?,
            Node::Symbol(_) => {
                if bela_core::assume::ask(e, bela_core::assume::Fact::Zero) == Some(true) {
                    BigRational::zero()
                } else {
                    let next = BigRational::from_integer((symbols.len() + 2).into());
                    symbols.entry(e.clone()).or_insert(next).clone()
                }
            }
            Node::Add(args) => {
                let mut total = BigRational::zero();
                for arg in args.iter() {
                    total += value(arg, symbols, cache)?;
                }
                total
            }
            Node::Mul(args) => {
                let mut total = BigRational::one();
                for arg in args.iter() {
                    total *= value(arg, symbols, cache)?;
                }
                total
            }
            Node::Pow([base, exponent]) => {
                let n = int_of(exponent)?.to_i32()?;
                if n.unsigned_abs() > 32 {
                    return None;
                }
                let base = value(base, symbols, cache)?;
                if base.is_zero() && n <= 0 {
                    return None;
                }
                let mut total = BigRational::one();
                for _ in 0..n.unsigned_abs() {
                    total *= &base;
                    if total.numer().bits() > 4096 || total.denom().bits() > 4096 {
                        return None;
                    }
                }
                if n < 0 { total.recip() } else { total }
            }
            _ => return None,
        };
        if result.numer().bits() > 4096 || result.denom().bits() > 4096 {
            return None;
        }
        cache.insert(e.clone(), result.clone());
        Some(result)
    }
    value(e, &mut HashMap::new(), &mut HashMap::new()).is_some_and(|v| !v.is_zero())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::Context;
    use bela_parsing::sympy::parse_expr;

    #[test]
    fn exact_nonzero_specializations_only_reject_identities() {
        bela_engine::install_all();
        let c = Context::new();
        for source in ["a+b", "(a-b)**2/(c+d)**4", "1/10**100"] {
            assert!(
                rational_counterexample(&parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
        for source in [
            "(a**2-b**2)/(a-b)-(a+b)",
            "(a-2)*(a-3)*(b-2)*(b-3)", // A sampled zero is not an identity proof.
            "sqrt(d**2)-d",            // Branch-sensitive expressions stay symbolic.
            "sin(x)",
            "0.1*a", // No floating-point counterexamples.
        ] {
            assert!(
                !rational_counterexample(&parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
    }

    #[test]
    fn noncommutative_and_fixed_zero_symbols_are_not_counterexamples() {
        bela_engine::install_all();
        let c = Context::new();
        use bela_core::assume::Fact;
        let nc = c.symbol_with("A", &[(Fact::Commutative, false)]).unwrap();
        let zero = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
        assert!(!rational_counterexample(&nc));
        assert!(!rational_counterexample(&zero));
    }

    #[test]
    fn a_specialization_at_a_pole_is_inconclusive() {
        bela_engine::install_all();
        let c = Context::new();
        // Each separate numerator/denominator specialization contains a zero.
        let a = c.symbol("a");
        let denominator = c.sub(&a, &c.integer(2)).unwrap();
        let expression = c.div(&c.one(), &denominator).unwrap();
        assert!(!rational_counterexample(&expression));
    }
}

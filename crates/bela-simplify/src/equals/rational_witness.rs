//! Bounded exact rational nonidentity certificates before costly cancellation.
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Integer, Number};
#[allow(unused_imports)]
use crate::prelude::*;

const MAX_NODES: usize = 1024;
const MAX_ARITY: usize = 256;
const MAX_BITS: usize = 4096;

fn bounded_rational(n: &Number) -> bool {
    !matches!(n, Number::Float(_)) && rational_bits(n) <= MAX_BITS
}

fn integer_bits(n: &Integer) -> usize {
    match n {
        Integer::Small(n) => (64 - n.unsigned_abs().leading_zeros() as usize).max(1),
        Integer::Big(n) => usize::try_from(n.bits()).unwrap_or(usize::MAX),
    }
}

fn rational_bits(n: &Number) -> usize {
    match n {
        Number::Integer(n) => integer_bits(n),
        Number::Rational(q) => integer_bits(q.numer()).max(integer_bits(q.denom())),
        Number::Float(_) => unreachable!("only exact rational intermediate values"),
    }
}

fn small_integer(e: &Expr) -> Option<i64> {
    match e.as_number()? {
        Number::Integer(i) => i.to_i64(),
        _ => None,
    }
}

// Exact special values only: never approximate a transcendental value or
// use a trigonometric identity to guess whether an expression is zero.
pub(super) fn exact_elementary(f: &Func) -> bool {
    matches!(
        f,
        Func::Exp
            | Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Log
    )
}

pub(super) fn exact_elementary_value(f: &Func, n: &Number) -> Option<Number> {
    match f {
        Func::Exp | Func::Cos | Func::Cosh if n.is_zero() => Some(Number::one()),
        Func::Sin | Func::Tan | Func::Sinh | Func::Tanh if n.is_zero() => Some(Number::zero()),
        Func::Log if n.is_one() => Some(Number::zero()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "rational_witness/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsRationalWitnessContext {
    /// True only when exact evaluation at an assumption-valid point has no
    /// undefined intermediate and gives a nonzero rational. No inference is
    /// made from zero values or from points outside a symbol's domain.
    fn exact_rational_nonzero_witness(&self, root: &Expr) -> bool;
}

impl EqualsRationalWitnessContext for crate::Context {
    fn exact_rational_nonzero_witness(&self, root: &Expr) -> bool {
        let mut seen = ExprSet::default();
        let mut stack = vec![(root.clone(), false)];
        let mut nodes = Vec::new();
        let mut symbols = Vec::new();
        while let Some((e, ready)) = stack.pop() {
            if !ready {
                if !seen.insert(e.clone()) {
                    continue;
                }
                if seen.len() > MAX_NODES || e.args().len() > MAX_ARITY {
                    return false;
                }
                match e.node() {
                    Node::Number(n) if bounded_rational(n) => (),
                    Node::Symbol(s)
                        if !s.is_wild()
                            && !s.is_wild_function()
                            && s.subclass().is_none()
                            && s.custom_assumptions().is_empty()
                            && ask(&e, Fact::Commutative) == Some(true) => {}
                    Node::Add(_) | Node::Mul(_) => (),
                    Node::Pow([_, n])
                        if n.as_number().is_none()
                            || small_integer(n).is_some_and(|n| (-16..=16).contains(&n)) => {}
                    Node::Func(f, args)
                        if args.len() == 1
                            && (matches!(f, Func::Conjugate | Func::Floor | Func::Ceiling)
                                || exact_elementary(f)) => {}
                    _ => return false,
                }
                stack.push((e.clone(), true));
                for arg in e.args() {
                    stack.push((arg.clone(), false));
                }
                continue;
            }
            if matches!(e.node(), Node::Symbol(_)) {
                symbols.push(e.clone());
            }
            nodes.push(e);
        }
        if symbols.is_empty() {
            return false;
        } // Preserve numeric-only error protocol.
        for trial in [1i64, 2, 3, 5, -1, -2, -3, 0, 4] {
            let mut values: ExprMap<Number> = ExprMap::default();
            let mut valid = true;
            for (index, e) in symbols.iter().enumerate() {
                let Node::Symbol(symbol) = e.node() else {
                    unreachable!()
                };
                let value = trial + (index % 4) as i64;
                let choice = [value, -value].into_iter().find(|&n| {
                    let point = self.number(Number::int(n));
                    symbol
                        .assumptions()
                        .iter()
                        .all(|&(fact, expected)| ask(&point, fact) == Some(expected))
                });
                if let Some(n) = choice {
                    values.insert(e.clone(), Number::int(n));
                } else {
                    valid = false;
                    break;
                }
            }
            if !valid {
                continue;
            }
            for e in &nodes {
                let result = match e.node() {
                    // Deprecated unreduced Rational constructors can store
                    // 0/q. Normalize exact values before any zero/sign test.
                    Node::Number(n) => n
                        .as_fraction()
                        .and_then(|(num, den)| Number::rational(num, den)),
                    Node::Symbol(_) => values.get(e).cloned(),
                    Node::Add(args) => args.iter().try_fold(Number::zero(), |v, a| {
                        let other = &values[a];
                        // Bound BOTH numerator and denominator before allocating
                        // the arithmetic result, even if reduction would shrink it.
                        if rational_bits(&v) + rational_bits(other) + 1 > MAX_BITS {
                            None
                        } else {
                            v.add(other)
                        }
                    }),
                    Node::Mul(args) => args.iter().try_fold(Number::one(), |v, a| {
                        let other = &values[a];
                        if rational_bits(&v) + rational_bits(other) > MAX_BITS {
                            None
                        } else {
                            v.mul(other)
                        }
                    }),
                    Node::Pow([b, n]) => values[n]
                        .as_integer()
                        .and_then(Integer::to_i64)
                        .filter(|power| (-16..=16).contains(power))
                        .and_then(|power| {
                            let base = &values[b];
                            // A symbolic exponent is evaluated only where it
                            // becomes a bounded integer. Reject 0**0 as well
                            // as every pole, without a branch/rounding guess.
                            if (base.is_zero() && power <= 0)
                                || rational_bits(base) * power.unsigned_abs() as usize > MAX_BITS
                            {
                                None
                            } else {
                                base.pow_integer(&Integer::from(power))
                            }
                        }),
                    // All preceding intermediate values are finite rationals,
                    // so conjugation is exactly the identity at this point.
                    Node::Func(Func::Conjugate, args) => values.get(&args[0]).cloned(),
                    Node::Func(f, args) if exact_elementary(f) => {
                        exact_elementary_value(f, &values[&args[0]])
                    }
                    Node::Func(f @ (Func::Floor | Func::Ceiling), args) => {
                        // Rounding a finite exact rational is defined and
                        // exact; never evaluate an opaque function parameter.
                        self.func_(*f, vec![self.number(values[&args[0]].clone())])
                            .as_number()
                            .filter(|n| bounded_rational(n))
                            .cloned()
                    }
                    _ => None,
                };
                if let Some(n) = result {
                    values.insert(e.clone(), n);
                } else {
                    valid = false;
                    break;
                } // Includes ANY intermediate pole.
            }
            if valid && values.get(root).is_some_and(|n| !n.is_zero()) {
                return true;
            }
        }
        false
    }
}

//! The handlers of the predicates (`sympy/assumptions/handlers/`).
//!
//! SymPy registers each handler on a class with `multipledispatch`; the
//! most specific class of the argument's MRO wins, and a handler raising
//! `MDNotImplementedError` passes to the next. Here [`mro`] lists the
//! dispatch classes of an expression and each predicate's `dispatch`
//! function matches on them in that order, returning [`Step::Next`] to fall
//! through.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod calculus;
pub mod common;
mod exp_pow;
pub mod matrices;
pub mod ntheory;
pub mod numeric;
pub mod order;
pub mod sets;

use super::ask::Asker;
use crate::Result;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Number;
use crate::predicate::Pred;

/// The result of one handler: a value, or `MDNotImplementedError`.
pub enum Step {
    Value(Option<bool>),
    Next,
}

pub use Step::{Next, Value};

/// `Value(Some(b))`.
pub fn yes(b: bool) -> Result<Step> {
    Ok(Value(Some(b)))
}

/// `Value(None)`.
pub fn unknown() -> Result<Step> {
    Ok(Value(None))
}

/// The SymPy classes of `e` that handlers are registered on, most specific
/// first, ending with `Basic` and `object`.
pub fn mro(e: &Expr) -> Vec<&'static str> {
    const ATOMIC: [&str; 5] = ["AtomicExpr", "Atom", "Expr", "Basic", "object"];
    let with = |head: &[&'static str], tail: &[&'static str]| -> Vec<&'static str> {
        head.iter().chain(tail.iter()).copied().collect()
    };
    let number = |head: &[&'static str]| -> Vec<&'static str> {
        let mut v: Vec<&'static str> = head.to_vec();
        v.push("Number");
        v.extend(ATOMIC);
        v
    };
    match e.node() {
        Node::Number(Number::Integer(_)) => number(&["Integer", "Rational"]),
        Node::Number(Number::Rational(_)) => number(&["Rational"]),
        Node::Number(Number::Float(_)) => number(&["Float"]),
        Node::Special(s) => match s {
            Special::NaN => number(&["NaN"]),
            Special::Infinity => number(&["Infinity"]),
            Special::NegativeInfinity => number(&["NegativeInfinity"]),
            Special::ComplexInfinity => with(&["ComplexInfinity"], &ATOMIC),
            Special::ImaginaryUnit => with(&["ImaginaryUnit"], &ATOMIC),
            Special::True => vec!["BooleanTrue", "BooleanAtom", "Boolean", "Basic", "object"],
            Special::False => vec!["BooleanFalse", "BooleanAtom", "Boolean", "Basic", "object"],
            _ => with(&[s.class_name(), "NumberSymbol"], &ATOMIC),
        },
        Node::Symbol(_) => vec![
            "Symbol",
            "AtomicExpr",
            "Atom",
            "Expr",
            "Boolean",
            "Basic",
            "object",
        ],
        Node::Add(_) => vec!["Add", "Expr", "Basic", "object"],
        Node::Mul(_) => vec!["Mul", "Expr", "Basic", "object"],
        Node::Pow(_) => vec!["Pow", "Expr", "Basic", "object"],
        Node::Func(f, _) => vec![f.name(), "Function", "Expr", "Basic", "object"],
        Node::Apply(..) => vec!["Function", "Expr", "Basic", "object"],
        Node::Compound(k, _) if let Some(c) = bela_matrices::MatClass::of(*k) => matrices::mro(c),
        Node::Compound(Compound::AppliedPredicate, _) => {
            vec!["AppliedPredicate", "Boolean", "Basic", "object"]
        }
        Node::Compound(k, _) if k.is_relational() => {
            vec![k.name(), "Relational", "Boolean", "Basic", "object"]
        }
        Node::Compound(k, _) if k.is_boolean() => vec![k.name(), "Boolean", "Basic", "object"],
        Node::Compound(..) if crate::build::logic::is_expr(e) => vec!["Expr", "Basic", "object"],
        Node::Compound(..) | Node::Str(_) => vec!["Basic", "object"],
        Node::Opaque(c, _) if c.is_expr() => vec!["Expr", "Basic", "object"],
        Node::Opaque(..) => vec!["Basic", "object"],
        // `Node` is `#[non_exhaustive]` outside the kernel
        _ => unreachable!(),
    }
}

impl Asker<'_> {
    /// `Predicate.eval(args, assumptions)` for a built-in unary or
    /// dispatched predicate: the handler, or None when there is none.
    pub fn dispatch(&self, p: Pred, args: &[Expr]) -> Result<Option<bool>> {
        if args.len() != 1 {
            // A unary handler given other arguments: no signature matches.
            return Ok(None);
        }
        let e = &args[0];
        for cls in mro(e) {
            // The scalars over matrices (`Trace`, `Determinant`,
            // `MatrixElement`) have handlers of their own.
            let scalar = match p {
                Pred::Integer | Pred::Real | Pred::Complex => {
                    matrices::scalar_of_elements(self, p, cls, e)?
                }
                Pred::Positive => matrices::positive_of(self, cls, e)?,
                Pred::Hermitian | Pred::Antihermitian => {
                    matrices::hermitian(self, p == Pred::Antihermitian, cls, e)?
                }
                _ => None,
            };
            if let Some(step) = scalar {
                if let Value(v) = step {
                    return Ok(v);
                }
                continue;
            }
            if cls == "Pow"
                && let Node::Pow([b, x]) = e.node()
                && matches!(b.node(), Node::Special(Special::E))
                && let Some(step) = exp_pow::handler(self, p, e, x)?
            {
                if let Value(v) = step {
                    return Ok(v);
                }
                continue;
            }
            let step = match p {
                Pred::Commutative => common::commutative(self, cls, e)?,
                Pred::IsTrue => common::is_true(self, cls, e)?,
                Pred::Finite => calculus::finite(self, cls, e)?,
                Pred::Infinite => calculus::infinite(self, cls, e)?,
                Pred::PositiveInfinite => calculus::positive_infinite(cls)?,
                Pred::NegativeInfinite => calculus::negative_infinite(cls)?,
                Pred::Prime => ntheory::prime(self, cls, e)?,
                Pred::Composite => ntheory::composite(self, cls, e)?,
                Pred::Even => ntheory::even(self, cls, e)?,
                Pred::Odd => ntheory::odd(self, cls, e)?,
                Pred::Negative => order::negative(self, cls, e)?,
                Pred::NonNegative => order::nonnegative(self, cls, e)?,
                Pred::NonZero => order::nonzero(self, cls, e)?,
                Pred::Zero => order::zero(self, cls, e)?,
                Pred::NonPositive => order::nonpositive(self, cls, e)?,
                Pred::Positive => order::positive(self, cls, e)?,
                Pred::ExtendedNegative
                | Pred::ExtendedPositive
                | Pred::ExtendedNonZero
                | Pred::ExtendedNonPositive
                | Pred::ExtendedNonNegative => order::extended(self, p, cls, e)?,
                Pred::Integer => sets::integer(self, cls, e)?,
                Pred::Rational => sets::rational(self, cls, e)?,
                Pred::Irrational => sets::irrational(self, cls, e)?,
                Pred::Real => sets::real(self, cls, e)?,
                Pred::ExtendedReal => sets::extended_real(self, cls, e)?,
                Pred::Hermitian => sets::hermitian(self, cls, e)?,
                Pred::Complex => sets::complex(self, cls, e)?,
                Pred::Imaginary => sets::imaginary(self, cls, e)?,
                Pred::Antihermitian => sets::antihermitian(self, cls, e)?,
                Pred::Algebraic => sets::algebraic(self, cls, e)?,
                Pred::Square => matrices::square(cls, e)?,
                Pred::Symmetric => matrices::symmetric(self, cls, e)?,
                Pred::Invertible => matrices::invertible(self, cls, e)?,
                Pred::Orthogonal => matrices::orthogonal(self, cls, e)?,
                Pred::Unitary => matrices::unitary(self, cls, e)?,
                Pred::FullRank => matrices::fullrank(self, cls, e)?,
                Pred::PositiveDefinite => matrices::positive_definite(self, cls, e)?,
                Pred::UpperTriangular => matrices::triangular(self, true, cls, e)?,
                Pred::LowerTriangular => matrices::triangular(self, false, cls, e)?,
                Pred::Diagonal => matrices::diagonal(self, cls, e)?,
                Pred::IntegerElements | Pred::RealElements | Pred::ComplexElements => {
                    matrices::elements(self, p, cls, e)?
                }
                _ => Next,
            };
            if let Value(v) = step {
                return Ok(v);
            }
        }
        Ok(None)
    }
}

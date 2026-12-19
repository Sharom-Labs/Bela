//! Checked, bounded native side conditions. These conservative proofs use no
//! legacy handler hooks, TLS, caller callbacks, or sampled facts.
use bela_core::{Compound, Expr, Func, Node, Number, Special, assume::Fact};

/// Exact small rational, with positive denominator.
pub fn rational(e: &Expr) -> Option<(i64, i64)> {
    match e.node() {
        Node::Number(Number::Integer(n)) => Some((n.to_i64()?, 1)),
        Node::Number(Number::Rational(r)) => Some((r.numer().to_i64()?, r.denom().to_i64()?)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub enum Goal {
    /// Finite and defined everywhere in the symbol's declared finite-real domain.
    TotalReal(Expr),
    /// A scalar symbol in the native finite-complex domain.
    FiniteScalarSymbol(Expr),
    Ordered(Expr, Expr),
    PositiveReal(Expr),
}

/// A replayable checked judgment. The typed judgment is deliberately narrow;
/// failure is unknown, never permission to rewrite.
#[derive(Clone, Debug)]
pub struct Proof(Goal);

impl Proof {
    pub fn replay(&self) -> bool {
        check(&self.0, &mut 2048)
    }
}

pub fn prove(goal: Goal) -> Option<Proof> {
    check(&goal, &mut 2048).then_some(Proof(goal))
}

fn check(goal: &Goal, budget: &mut usize) -> bool {
    match goal {
        Goal::TotalReal(expr) => total(expr, budget, 0),
        Goal::FiniteScalarSymbol(expr) => {
            matches!(expr.node(), Node::Symbol(s) if !s.assumptions().contains(&(Fact::Finite, false)))
                && bela_core::assume::commutes(expr)
        }
        Goal::PositiveReal(expr) => positive_surd(expr, budget, 0),
        Goal::Ordered(a, b) => match (rational(a), rational(b)) {
            (Some((a, b)), Some((c, d))) => {
                i128::from(a) * i128::from(d) <= i128::from(c) * i128::from(b)
            }
            _ => false,
        },
    }
}

fn total(e: &Expr, budget: &mut usize, depth: usize) -> bool {
    if *budget == 0 || depth >= 48 {
        return false;
    }
    *budget -= 1;
    let mut recurse = |args: &[Expr]| args.iter().all(|a| total(a, budget, depth + 1));
    match e.node() {
        Node::Number(Number::Integer(_) | Number::Rational(_))
        | Node::Special(Special::Pi | Special::E) => true,
        Node::Symbol(s) => {
            let facts = s.assumptions();
            !facts.contains(&(Fact::Real, false))
                && !facts.contains(&(Fact::Finite, false))
                && facts.iter().any(|(fact, value)| {
                    *value
                        && matches!(
                            fact,
                            Fact::Real
                                | Fact::Positive
                                | Fact::Negative
                                | Fact::Integer
                                | Fact::Rational
                        )
                })
        }
        Node::Add(args)
        | Node::Mul(args)
        | Node::Func(
            Func::Min
            | Func::Max
            | Func::Sin
            | Func::Cos
            | Func::Abs
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Exp,
            args,
        ) => recurse(args),
        Node::Func(Func::Log, args) if args.len() == 1 => {
            positive_surd(&args[0], budget, depth + 1)
        }
        Node::Pow([base, exponent]) => match rational(exponent) {
            Some((n, 1)) if n > 0 => recurse(std::slice::from_ref(base)),
            Some((1, 2 | 3)) => positive_surd(base, budget, depth + 1),
            _ => false,
        },
        _ => false,
    }
}

fn positive_surd(e: &Expr, budget: &mut usize, depth: usize) -> bool {
    if *budget == 0 || depth >= 48 {
        return false;
    }
    *budget -= 1;
    if let Some((n, _)) = rational(e) {
        return n > 0;
    }
    match e.node() {
        Node::Symbol(s) => {
            s.assumptions().contains(&(Fact::Positive, true))
                && !s.assumptions().contains(&(Fact::Real, false))
                && !s.assumptions().contains(&(Fact::Finite, false))
        }
        Node::Func(Func::Exp, a) if a.len() == 1 => total(&a[0], budget, depth + 1),
        Node::Add(args) | Node::Mul(args) => {
            args.iter().all(|a| positive_surd(a, budget, depth + 1))
        }
        Node::Pow([base, power]) if matches!(rational(power), Some((1, 2 | 3))) => {
            positive_surd(base, budget, depth + 1)
        }
        _ => false,
    }
}

/// Admits only comparisons whose two sides are finite reals, not opaque tests
/// or arbitrary user predicates. Both proofs are retained by the consumer.
pub fn comparison(e: &Expr) -> Option<[Proof; 2]> {
    let Node::Compound(kind, args) = e.node() else {
        return None;
    };
    if !matches!(
        kind,
        Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan
    ) {
        return None;
    }
    let [a, b] = &**args else {
        return None;
    };
    Some([
        prove(Goal::TotalReal(a.clone()))?,
        prove(Goal::TotalReal(b.clone()))?,
    ])
}

/// Admission of exact samples. Unknown user facts are not ignored.
pub fn sample_allowed(symbol: &Expr, value: &Expr) -> bool {
    let (Node::Symbol(s), Some((n, d))) = (symbol.node(), rational(value)) else {
        return false;
    };
    s.custom_assumptions().is_empty()
        && s.given().iter().all(|(fact, truth)| match fact {
            Fact::Real
            | Fact::Finite
            | Fact::Rational
            | Fact::Complex
            | Fact::Commutative
            | Fact::ExtendedReal
            | Fact::Algebraic => *truth,
            Fact::Integer => *truth == (d == 1),
            Fact::Positive => *truth == (n > 0),
            Fact::Negative => *truth == (n < 0),
            Fact::Nonnegative => *truth == (n >= 0),
            Fact::Nonpositive => *truth == (n <= 0),
            Fact::Nonzero => *truth == (n != 0),
            Fact::Zero => *truth == (n == 0),
            _ => false,
        })
}

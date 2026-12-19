//! Opt-in Rust-native assumptions. No SymPy dispatch or unchecked fallback.
pub(crate) mod affine;
mod conditions;
#[cfg(test)]
mod corpus;
mod exp_order;
pub mod holes;

mod linear;
mod order;
pub mod scope;

const NATIVE_CERTIFICATE_VERSION: u32 = 2;

use num_rational::BigRational as Q;
use bela_core::expr::{Expr, Func, Node};
use bela_core::predicate::{Pred, as_applied_builtin};

/// Affine inequality `sum(coefficients[i] * x[i]) + constant <= 0`
/// (or `< 0` when strict), over finite real variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linear {
    pub coefficients: Vec<Q>,
    pub constant: Q,
    pub strict: bool,
}

#[derive(Clone, Debug)]
enum Trace {
    ExpOrder(exp_order::Proof),
    Affine(affine::Proof),
    Order(order::Proof),
    Linear {
        premises: Vec<Linear>,
        query: Linear,
        witness: Vec<Q>,
        weights: Vec<(usize, Q)>,
        negated: bool,
    },
    Parity {
        coefficients: Vec<Q>,
        constant: Q,
        residues: Vec<Option<bool>>,
        requested_odd: bool,
        odd: bool,
    },
    AcosZero {
        proposition: Expr,
        premise: Expr,
    },
    Pythagorean {
        proposition: Expr,
    },
}

/// A checked claim bound to its exact query and copied premises. The private
/// trace is replayable without asking either engine or rerunning proof search.
#[derive(Clone, Debug)]
pub struct Certificate(Trace, u32);

impl Certificate {
    /// Recheck this exact claim; `None` means the evidence was rejected.
    pub fn replay(&self) -> Option<bool> {
        if self.1 != NATIVE_CERTIFICATE_VERSION {
            return None;
        }
        match &self.0 {
            Trace::ExpOrder(proof) => proof.replay(),
            Trace::Affine(proof) => proof.replay(),
            Trace::Order(proof) => proof.replay(),
            Trace::Linear {
                premises,
                query,
                witness,
                weights,
                negated,
            } => {
                validate_linear(premises, query, witness)?;
                let goal = polarity(query, *negated);
                check_linear(premises, &goal, weights).then_some(!negated)
            }
            Trace::Parity {
                coefficients,
                constant,
                residues,
                requested_odd,
                odd,
            } => (affine_parity(coefficients, constant, residues)? == *odd)
                .then_some(odd == requested_odd),
            Trace::AcosZero {
                proposition,
                premise,
            } => acos_zero(proposition, premise).then_some(true),
            Trace::Pythagorean { proposition } => pythagorean(proposition).then_some(true),
        }
    }
    fn checked(trace: Trace) -> Option<Self> {
        let proof = Self(trace, NATIVE_CERTIFICATE_VERSION);
        proof.replay()?;
        Some(proof)
    }
}

fn rational(n: i64) -> Q {
    Q::from_integer(n.into())
}
fn bounded(x: &Q) -> bool {
    x.denom() > &0.into() && x.numer().bits() <= 1024 && x.denom().bits() <= 1024
}
fn validate_linear(premises: &[Linear], goal: &Linear, witness: &[Q]) -> Option<()> {
    if witness.len() > linear::VARIABLES
        || premises.len() > linear::PREMISES
        || !witness.iter().all(bounded)
    {
        return None;
    }
    for row in premises.iter().chain([goal]) {
        if row.coefficients.len() != witness.len()
            || !row.coefficients.iter().chain([&row.constant]).all(bounded)
        {
            return None;
        }
    }
    premises
        .iter()
        .all(|row| {
            let value = row
                .coefficients
                .iter()
                .zip(witness)
                .fold(row.constant.clone(), |v, (c, x)| v + c * x);
            value < rational(0) || (!row.strict && value == rational(0))
        })
        .then_some(())
}
fn polarity(query: &Linear, negate: bool) -> Linear {
    if !negate {
        return query.clone();
    }
    Linear {
        coefficients: query.coefficients.iter().map(|x| -x).collect(),
        constant: -&query.constant,
        strict: !query.strict,
    }
}
fn check_linear(premises: &[Linear], goal: &Linear, weights: &[(usize, Q)]) -> bool {
    if weights.len() > linear::PREMISES {
        return false;
    }
    let mut sum = vec![rational(0); goal.coefficients.len()];
    let mut constant = rational(0);
    let mut strict = false;
    for (i, w) in weights {
        let Some(row) = premises.get(*i) else {
            return false;
        };
        if !bounded(w) || w <= &rational(0) {
            return false;
        }
        for (s, c) in sum.iter_mut().zip(&row.coefficients) {
            *s += w * c;
        }
        constant += w * &row.constant;
        strict |= row.strict;
    }
    sum == goal.coefficients
        && (constant > goal.constant || (constant == goal.constant && (!goal.strict || strict)))
}

/// Decide strict or weak rational affine order within resource limits.
/// A caller-supplied rational point is independently checked for feasibility.
/// Unsupported or unproved queries return `None`, never a guessed truth value.
pub fn ask_linear(premises: &[Linear], query: &Linear, witness: &[Q]) -> Option<Certificate> {
    validate_linear(premises, query, witness)?;
    for negated in [false, true] {
        let goal = polarity(query, negated);
        if let Some(weights) = linear::prove(premises, &goal) {
            if let Some(proof) = Certificate::checked(Trace::Linear {
                premises: premises.to_vec(),
                query: query.clone(),
                witness: witness.to_vec(),
                weights,
                negated,
            }) {
                return Some(proof);
            }
        }
    }
    None
}

fn bit(q: &Q) -> Option<bool> {
    if !bounded(q) || !q.is_integer() {
        return None;
    }
    Some(q.to_integer() % 2 != 0.into())
}
fn affine_parity(coefficients: &[Q], constant: &Q, residues: &[Option<bool>]) -> Option<bool> {
    if coefficients.len() > 32 || coefficients.len() != residues.len() {
        return None;
    }
    let mut odd = bit(constant)?;
    for (c, r) in coefficients.iter().zip(residues) {
        if bit(c)? {
            odd ^= (*r)?;
        }
    }
    Some(odd)
}

/// Decide an affine congruence modulo 2 over explicitly integer variables.
/// Each variable has at most one premise (`Some(true)` is odd, `None` unset),
/// so these premises are jointly realized by choosing 0 or 1 for each variable.
pub fn ask_parity(
    coefficients: &[Q],
    constant: &Q,
    residues: &[Option<bool>],
    requested_odd: bool,
) -> Option<Certificate> {
    let odd = affine_parity(coefficients, constant, residues)?;
    Certificate::checked(Trace::Parity {
        coefficients: coefficients.to_vec(),
        constant: constant.clone(),
        residues: residues.to_vec(),
        requested_odd,
        odd,
    })
}

fn unary(e: &Expr, p: Pred) -> Option<&Expr> {
    let (pred, args) = as_applied_builtin(e)?;
    match args {
        [x] if pred == p => Some(x),
        _ => None,
    }
}
fn function(e: &Expr, f: Func) -> Option<&Expr> {
    match e.node() {
        Node::Func(fun, args) if *fun == f => match args.as_ref() {
            [arg] => Some(arg),
            _ => None,
        },
        _ => None,
    }
}
fn number(e: &Expr, n: i64) -> bool {
    matches!(e.node(), Node::Number(num) if num.to_big_rational() == Some(rational(n)))
}
fn acos_zero(proposition: &Expr, premise: &Expr) -> bool {
    let Some(x) = unary(proposition, Pred::Positive).and_then(|e| function(e, Func::Acos)) else {
        return false;
    };
    // Reject arbitrary constructor premises (no partial context admission).
    let grounded = number(x, 0)
        || matches!(x.node(), Node::Symbol(s) if s.given().is_empty() && s.custom_assumptions().is_empty() && s.wild().is_none() && s.subclass().is_none());
    grounded && unary(premise, Pred::Zero) == Some(x)
}
fn square(e: &Expr, f: Func) -> Option<&Expr> {
    match e.node() {
        Node::Pow([base, exponent]) if number(exponent, 2) => function(base, f),
        _ => None,
    }
}
fn pythagorean(proposition: &Expr) -> bool {
    let Some(e) = unary(proposition, Pred::Zero) else {
        return false;
    };
    let Node::Add(args) = e.node() else {
        return false;
    };
    if args.len() != 3 || !args.iter().any(|e| number(e, -1)) {
        return false;
    }
    let Some(a) = args.iter().find_map(|e| square(e, Func::Cos)) else {
        return false;
    };
    args.iter().find_map(|e| square(e, Func::Sin)) == Some(a)
        && matches!(a.node(), Node::Number(n) if n.to_big_rational().is_some_and(|q| bounded(&q)))
}

/// Check finite-real affine and function order and the named theorem rules
/// `acos(0) = π/2 > 0` (principal branch), and `sin(t)^2 + cos(t)^2 = 1`
/// for an exact rational argument. Unsupported premises are never dropped.
pub fn ask(proposition: &Expr, premises: &[Expr]) -> Option<Certificate> {
    exp_order::ask(proposition, premises)
        .or_else(|| affine::ask(proposition, premises))
        .or_else(|| order::ask(proposition, premises))
        .or_else(|| match premises {
            [] => Certificate::checked(Trace::Pythagorean {
                proposition: proposition.clone(),
            }),
            [premise] => {
                proposition
                    .context()
                    .check_all([proposition, premise])
                    .ok()?;
                Certificate::checked(Trace::AcosZero {
                    proposition: proposition.clone(),
                    premise: premise.clone(),
                })
            }
            _ => None,
        })
}

#[cfg(test)]
#[path = "native/tests.rs"]
mod tests;

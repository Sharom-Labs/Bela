//! Whether arguments are what the catalogue says that a class takes.
//!
//! The writer and the reader ask the same question, so that every file that
//! is written can be read.

use std::collections::HashMap;

use bela_core::{Compound, Expr, Node, Number, Special, matrix_node};

use crate::catalogue::{Class, Head, Kind, Shape};

/// What was found out about arguments that many nodes can share.
#[derive(Default)]
pub(crate) struct Known {
    signatures: HashMap<Expr, bool>,
    degrees: HashMap<Expr, Option<i64>>,
}

pub(crate) fn fits(class: &Class, args: &[Expr], known: &mut Known) -> bool {
    class.shapes.iter().any(|shape| takes(shape, args, known))
        && match class.head {
            Head::Compound(Compound::Subs) => pairs(&args[1], &args[2]),
            // One set for each argument of the function.
            Head::Compound(Compound::ImageSet) => parameters(&args[0]) == Some(args.len() - 1),
            Head::Compound(Compound::CRootOf) => integer(&args[1])
                .and_then(bela_core::Integer::to_i64)
                .zip(known.degree(&args[0]))
                .is_some_and(|(index, degree)| (0..degree).contains(&index)),
            _ => true,
        }
}

impl Known {
    fn signature(&mut self, e: &Expr) -> bool {
        if let Some(known) = self.signatures.get(e) {
            return *known;
        }
        let result = is_signature(e);
        self.signatures.insert(e.clone(), result);
        result
    }

    fn degree(&mut self, e: &Expr) -> Option<i64> {
        if let Some(known) = self.degrees.get(e) {
            return *known;
        }
        let result = degree(e);
        self.degrees.insert(e.clone(), result);
        result
    }
}

/// The degree of a polynomial in one symbol with integer coefficients, or
/// `None` for anything else. It must be written as the engine does: a sum
/// with one term `c`, `x`, `c*x`, `x**n`, or `c*x**n` for each exponent.
fn degree(e: &Expr) -> Option<i64> {
    let Node::Add(terms) = e.node() else {
        return None;
    };
    let mut symbol = None;
    let mut exponents = std::collections::HashSet::new();
    for term in terms.iter() {
        let power = match term.node() {
            Node::Mul(factors) => match &factors[..] {
                [a, b] if integer(a).is_some() => b,
                [a, b] if integer(b).is_some() => a,
                _ => return None,
            },
            _ => term,
        };
        let (base, n) = match power.node() {
            Node::Number(Number::Integer(_)) if power == term => (None, 0),
            Node::Pow([base, n]) => (Some(base), integer(n)?.to_i64().filter(|n| *n > 1)?),
            _ => (Some(power), 1),
        };
        if let Some(base) = base
            && !(is_symbol(base) && symbol.get_or_insert(base) == &base)
        {
            return None;
        }
        if !exponents.insert(n) {
            return None;
        }
    }
    exponents.into_iter().max()
}

/// The different variables of a `Subs`, with one point for each.
fn pairs(variables: &Expr, points: &Expr) -> bool {
    let variables = variables.args();
    let different: std::collections::HashSet<_> = variables.iter().collect();
    different.len() == variables.len() && variables.len() == points.args().len()
}

/// How many arguments a `Lambda` takes.
fn parameters(e: &Expr) -> Option<usize> {
    items(e, Compound::Lambda)
        .and_then(|args| tuple(&args[0]))
        .map(<[Expr]>::len)
}

fn takes(shape: &Shape, args: &[Expr], known: &mut Known) -> bool {
    let Some((fixed, rest)) = args.split_at_checked(shape.fixed.len()) else {
        return false;
    };
    fixed
        .iter()
        .zip(&shape.fixed)
        .all(|(a, k)| is(a, *k, known))
        && match shape.rest {
            Some(kind) => rest.iter().all(|a| is(a, kind, known)),
            None => rest.is_empty(),
        }
}

fn is(e: &Expr, kind: Kind, known: &mut Known) -> bool {
    match kind {
        Kind::Any => true,
        Kind::Class(class) => items(e, class).is_some(),
        Kind::Str => matches!(e.node(), Node::Str(_)),
        Kind::Symbol => is_symbol(e),
        Kind::Bool => matches!(e.node(), Node::Special(Special::True | Special::False)),
        Kind::Count => tuple(e).is_some_and(|t| t.len() == 2),
        Kind::Limits => tuple(e).is_some_and(|t| (1..=3).contains(&t.len())),
        Kind::Point => tuple(e).is_some_and(|t| t.len() == 2 && is_symbol(&t[0])),
        Kind::Variables => tuple(e).is_some_and(|t| !t.is_empty() && t.iter().all(is_symbol)),
        Kind::Slice => tuple(e).is_some_and(|t| t.len() == 3),
        Kind::Signature => known.signature(e),
        Kind::Direction => match e.node() {
            Node::Symbol(s) => {
                matches!(s.name(), "+" | "-" | "+-")
                    && s.given().is_empty()
                    && s.custom_assumptions().is_empty()
                    && s.dummy_index().is_none()
                    && s.wild().is_none()
                    && !s.is_wild_function()
            }
            _ => false,
        },
        Kind::Index => integer(e).is_some_and(|i| !i.is_negative()),
        Kind::Pair => tuple(e).is_some_and(|t| t.len() == 2),
        Kind::Function1 => parameters(e) == Some(1),
        Kind::Parameters => items(e, Compound::TupleArg).is_some_and(|both| {
            both.len() == 2 && both.iter().all(|a| items(a, Compound::TupleArg).is_some())
        }),
        Kind::Function2 => parameters(e) == Some(2),
        Kind::Explicit => matrix_node::explicit_kind(e).is_some(),
        Kind::MinusOne => integer(e).is_some_and(|i| i.to_i64() == Some(-1)),
    }
}

fn items(e: &Expr, class: Compound) -> Option<&[Expr]> {
    match e.node() {
        Node::Compound(k, args) if *k == class => Some(args),
        _ => None,
    }
}

fn tuple(e: &Expr) -> Option<&[Expr]> {
    items(e, Compound::Tuple)
}

fn integer(e: &Expr) -> Option<&bela_core::Integer> {
    match e.node() {
        Node::Number(Number::Integer(i)) => Some(i),
        _ => None,
    }
}

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// Tuples of tuples and symbols, none of them twice. So shared parts are
/// looked at once, and the time is not exponential.
fn is_signature(e: &Expr) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![e];
    if tuple(e).is_none() {
        return false;
    }
    while let Some(e) = stack.pop() {
        match tuple(e) {
            Some([]) => {}
            Some(items) if seen.insert(e.clone()) => stack.extend(items),
            None if is_symbol(e) && seen.insert(e.clone()) => {}
            _ => return false,
        }
    }
    true
}

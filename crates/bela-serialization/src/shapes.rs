//! Whether arguments are what the catalogue says that a class takes.
//!
//! The writer and the reader ask the same question, so that every file that
//! is written can be read.

use bela_core::{Compound, Expr, Node, Number, Special};

use crate::catalogue::{Class, Head, Kind, Shape};

pub(crate) fn fits(class: &Class, args: &[Expr]) -> bool {
    class.shapes.iter().any(|shape| takes(shape, args))
        && (class.head != Head::Compound(Compound::Subs) || pairs(&args[1], &args[2]))
}

/// The different variables of a `Subs`, with one point for each.
fn pairs(variables: &Expr, points: &Expr) -> bool {
    let variables = variables.args();
    let different: std::collections::HashSet<_> = variables.iter().collect();
    different.len() == variables.len() && variables.len() == points.args().len()
}

fn takes(shape: &Shape, args: &[Expr]) -> bool {
    let Some((fixed, rest)) = args.split_at_checked(shape.fixed.len()) else {
        return false;
    };
    fixed.iter().zip(&shape.fixed).all(|(a, k)| is(a, *k))
        && match shape.rest {
            Some(kind) => rest.iter().all(|a| is(a, kind)),
            None => rest.is_empty(),
        }
}

fn is(e: &Expr, kind: Kind) -> bool {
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
        Kind::Signature => is_signature(e),
        Kind::Direction => match e.node() {
            Node::Symbol(s) => matches!(s.name(), "+" | "-" | "+-"),
            _ => false,
        },
        Kind::Index => integer(e).is_some_and(|i| !i.is_negative()),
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

/// Shared parts are looked at once, so that the time is not exponential.
fn is_signature(e: &Expr) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![e];
    if tuple(e).is_none() {
        return false;
    }
    while let Some(e) = stack.pop() {
        match tuple(e) {
            Some(items) if seen.insert(e.id()) => stack.extend(items),
            Some(_) => {}
            None if is_symbol(e) => {}
            None => return false,
        }
    }
    true
}

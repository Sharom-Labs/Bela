//! Finite domain distinctions are in the type vocabulary, not string labels.

use std::collections::{HashMap, hash_map::Entry};
use bela_core::expr::Expr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Property {
    Defined,
    FiniteComplex,
    FiniteReal,
    FiniteComplexNonzero,
    FiniteRealNonzero,
    NotEqualZero,
    Zero,
    PositiveFiniteReal,
    NegativeFiniteReal,
    Infinite,
    Nan,
}

impl Property {
    pub(crate) const ALL: [Self; 11] = [
        Self::Defined,
        Self::FiniteComplex,
        Self::FiniteReal,
        Self::FiniteComplexNonzero,
        Self::FiniteRealNonzero,
        Self::NotEqualZero,
        Self::Zero,
        Self::PositiveFiniteReal,
        Self::NegativeFiniteReal,
        Self::Infinite,
        Self::Nan,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Subject {
    universe: u64,
    pub(crate) index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Sign {
    Positive,
    Negative,
}

impl Sign {
    pub(crate) fn flipped(self) -> Self {
        match self {
            Self::Positive => Self::Negative,
            Self::Negative => Self::Positive,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Atom {
    pub(crate) subject: Subject,
    pub(crate) property: Property,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Literal {
    pub(crate) atom: Atom,
    pub(crate) sign: Sign,
}

impl Literal {
    pub(crate) fn new(subject: Subject, property: Property, sign: Sign) -> Self {
        Self {
            atom: Atom { subject, property },
            sign,
        }
    }
    pub(crate) fn flipped(self) -> Self {
        Self {
            sign: self.sign.flipped(),
            ..self
        }
    }
}

/// Immutable query arena. It owns interned expression handles, so an expression
/// identity cannot be reused while a snapshot/certificate is being checked.
/// Subject indices are local and branded; a different arena is never equivalent.
#[derive(Debug)]
pub(crate) struct Universe {
    id: u64,
    expressions: Vec<Expr>,
    indices: HashMap<Expr, usize>,
}

impl Universe {
    pub(crate) fn new(expressions: impl IntoIterator<Item = Expr>) -> Self {
        let mut arena = Self {
            id: super::fresh_id(),
            expressions: Vec::new(),
            indices: HashMap::new(),
        };
        for expression in expressions {
            if let Entry::Vacant(entry) = arena.indices.entry(expression.clone()) {
                entry.insert(arena.expressions.len());
                arena.expressions.push(expression);
            }
        }
        arena
    }
    pub(crate) fn subject(&self, expression: &Expr) -> Option<Subject> {
        self.indices.get(expression).map(|&index| Subject {
            universe: self.id,
            index,
        })
    }
    pub(crate) fn subjects(&self) -> impl Iterator<Item = Subject> + '_ {
        (0..self.expressions.len()).map(|index| Subject {
            universe: self.id,
            index,
        })
    }
    pub(crate) fn len(&self) -> usize {
        self.expressions.len()
    }
    pub(crate) fn expressions(&self) -> &[Expr] {
        &self.expressions
    }
    pub(crate) fn owns(&self, subject: Subject) -> bool {
        subject.universe == self.id && subject.index < self.len()
    }
}

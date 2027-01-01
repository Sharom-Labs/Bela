//! The classes that files can hold, from `catalogue.txt`.

use std::collections::HashMap;
use std::sync::LazyLock;

use bela_core::{Compound, Func, Special};
use bela_matrices::expressions::MatClass;

/// What an argument must be. The meaning is explained in `catalogue.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Any,
    Class(Compound),
    Str,
    Symbol,
    Bool,
    Count,
    Limits,
    Point,
    Slice,
    Variables,
    Signature,
    Direction,
    Index,
    MinusOne,
    Pair,
    Function1,
    Function2,
    Parameters,
    Explicit,
}

/// One list of arguments that a class takes.
#[derive(Debug)]
pub(crate) struct Shape {
    pub fixed: Vec<Kind>,
    /// What any number of further arguments must be.
    pub rest: Option<Kind>,
}

/// The engine's name of a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Head {
    Add,
    Mul,
    Pow,
    Special(Special),
    Func(Func),
    Compound(Compound),
}

/// Which order marks a class may have in files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// The order of the arguments has a meaning.
    Given,
    /// The usual objects have the standard order, held ones any.
    Either,
    /// The engine sorts always.
    Standard,
}

#[derive(Debug)]
pub(crate) struct Class {
    /// The name in files, which may differ from the class's own.
    pub name: &'static str,
    pub revision: u64,
    /// The first release that reads it.
    pub since: [u64; 3],
    pub head: Head,
    pub order: Order,
    pub shapes: Vec<Shape>,
}

/// The classes in the order of the catalogue.
pub(crate) static CLASSES: LazyLock<Vec<Class>> = LazyLock::new(|| {
    include_str!("catalogue.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| class(line).unwrap_or_else(|| panic!("catalogue: {line}")))
        .collect()
});

static BY_HEAD: LazyLock<HashMap<Head, usize>> = LazyLock::new(|| {
    CLASSES
        .iter()
        .enumerate()
        .map(|(i, c)| (c.head, i))
        .collect()
});

static BY_NAME: LazyLock<HashMap<(&str, u64), usize>> = LazyLock::new(|| {
    let key = |c: &'static Class| (c.name, c.revision);
    CLASSES
        .iter()
        .enumerate()
        .map(|(i, c)| (key(c), i))
        .collect()
});

/// The number of the class that `head` is written as.
pub(crate) fn of_head(head: Head) -> Option<usize> {
    BY_HEAD.get(&head).copied()
}

pub(crate) fn of_name(name: &str, revision: u64) -> Option<usize> {
    BY_NAME.get(&(name, revision)).copied()
}

fn class(line: &'static str) -> Option<Class> {
    let (row, shapes) = line.split_once(':')?;
    let mut row = row.split_whitespace();
    let name = row.next()?;
    let revision = row.next()?.parse().ok()?;
    let mut since = row.next()?.split('.').map(str::parse);
    let mut number = || since.next()?.ok();
    let order = match row.next() {
        None => Order::Given,
        Some("either") => Order::Either,
        Some("standard") => Order::Standard,
        Some(_) => return None,
    };
    Some(Class {
        name,
        revision,
        since: [number()?, number()?, number()?],
        head: head(name)?,
        order,
        shapes: shapes.split('|').map(shape).collect::<Option<_>>()?,
    })
}

fn shape(text: &str) -> Option<Shape> {
    let mut shape = Shape {
        fixed: Vec::new(),
        rest: None,
    };
    for argument in text.split_whitespace() {
        let (argument, many) = match argument.strip_suffix('*') {
            Some(argument) => (argument, true),
            None => (argument, false),
        };
        let kind = match argument.split_once(':') {
            Some((_, kind)) => kind_named(kind)?,
            None => Kind::Any,
        };
        if many {
            shape.rest = Some(kind);
        } else {
            shape.fixed.push(kind);
        }
    }
    Some(shape)
}

fn kind_named(name: &str) -> Option<Kind> {
    Some(match name {
        "Tuple" => Kind::Class(Compound::Tuple),
        "TupleArg" => Kind::Class(Compound::TupleArg),
        "Lambda" => Kind::Class(Compound::Lambda),
        "ExprCondPair" => Kind::Class(Compound::ExprCondPair),
        "Str" => Kind::Str,
        "symbol" => Kind::Symbol,
        "bool" => Kind::Bool,
        "Count" => Kind::Count,
        "Limits" => Kind::Limits,
        "Point" => Kind::Point,
        "Slice" => Kind::Slice,
        "Variables" => Kind::Variables,
        "Signature" => Kind::Signature,
        "Direction" => Kind::Direction,
        "Index" => Kind::Index,
        "MinusOne" => Kind::MinusOne,
        "Bounds" => Kind::Slice,
        "Pair" => Kind::Pair,
        "Function1" => Kind::Function1,
        "Function2" => Kind::Function2,
        "Parameters" => Kind::Parameters,
        "Explicit" => Kind::Explicit,
        _ => return None,
    })
}

/// The structural classes of the catalogue whose names are the engine's.
/// Listed one by one: a class enters the format only on purpose.
const COMPOUNDS: &[Compound] = &[
    Compound::UnevaluatedExpr,
    Compound::Derivative,
    Compound::Subs,
    Compound::Integral,
    Compound::NonElementaryIntegral,
    Compound::Sum,
    Compound::Product,
    Compound::Limit,
    Compound::Order,
    Compound::Lambda,
    Compound::IdentityFunction,
    Compound::ExprCondPair,
    Compound::AccumBounds,
    Compound::CRootOf,
    Compound::RootSum,
    Compound::Tuple,
    Compound::TupleArg,
    Compound::Equality,
    Compound::Unequality,
    Compound::StrictLessThan,
    Compound::LessThan,
    Compound::StrictGreaterThan,
    Compound::GreaterThan,
    Compound::And,
    Compound::Or,
    Compound::Xor,
    Compound::Nand,
    Compound::Nor,
    Compound::Xnor,
    Compound::Equivalent,
    Compound::Not,
    Compound::Implies,
    Compound::ITE,
    Compound::Contains,
    Compound::EmptySet,
    Compound::UniversalSet,
    Compound::Naturals,
    Compound::Naturals0,
    Compound::Integers,
    Compound::Rationals,
    Compound::Reals,
    Compound::Complexes,
    Compound::Interval,
    Compound::FiniteSet,
    Compound::Union,
    Compound::Intersection,
    Compound::ProductSet,
    Compound::DisjointUnion,
    Compound::Complement,
    Compound::SymmetricDifference,
    Compound::Range,
    Compound::ImageSet,
    Compound::ConditionSet,
    Compound::PowerSet,
    Compound::CartesianComplexRegion,
    Compound::PolarComplexRegion,
    Compound::MatrixSet,
];

fn head(name: &str) -> Option<Head> {
    match name {
        "Add" => return Some(Head::Add),
        "Mul" => return Some(Head::Mul),
        "Pow" => return Some(Head::Pow),
        _ => {}
    }
    let special = Special::ALL.into_iter().find(|s| s.class_name() == name);
    let compound = || COMPOUNDS.iter().copied().find(|c| c.name() == name);
    let matrix = || MatClass::from_name(name).map(MatClass::head);
    special
        .map(Head::Special)
        .or_else(|| compound().or_else(matrix).map(Head::Compound))
        .or_else(|| Func::from_name(name).map(Head::Func))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_its_own_class() {
        assert_eq!(CLASSES.len(), 260);
        assert_eq!(BY_HEAD.len(), CLASSES.len());
        assert_eq!(BY_NAME.len(), CLASSES.len());
    }

    #[test]
    fn names_that_differ_only_in_case_are_different_classes() {
        let head = |name| CLASSES[of_name(name, 1).unwrap()].head;
        assert_eq!(head("Catalan"), Head::Special(Special::Catalan));
        assert_eq!(head("catalan"), Head::Func(Func::Catalan));
        assert_eq!(head("adjoint"), Head::Func(Func::Adjoint));
        assert_eq!(head("Adjoint"), Head::Compound(MatClass::Adjoint.head()));
    }
}

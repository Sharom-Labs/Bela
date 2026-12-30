//! What a file can hold: expressions, and the Python containers and scalars
//! that a program keeps them in.

use std::sync::Arc;

use bela_core::Expr;
use bela_core::function::FunctionHead;
use num_bigint::BigInt;

/// One value. A `Shared` or an `Arc` is one object: the same one twice is
/// stored once and comes back as one, and two equal ones stay two.
#[derive(Clone, Debug)]
pub enum Value {
    /// An expression, polynomial, or immutable matrix.
    Expr(Expr),
    /// An undefined function, not applied.
    Function(FunctionHead),
    /// A mutable matrix.
    Matrix(Arc<Matrix>),
    None,
    Bool(bool),
    Int(BigInt),
    /// The bits of a double, so that `-0.0` and every NaN are kept.
    Float(u64),
    Complex(u64, u64),
    Str(Arc<str>),
    Tuple(Shared<Value>),
    List(Shared<Value>),
    /// The items in the order of the dict.
    Dict(Shared<(Value, Value)>),
    Set(Shared<Value>),
    FrozenSet(Shared<Value>),
}

/// The items of a container, with an address of their own. (An empty
/// `Arc<[T]>` has none: all empty ones may be at one address.)
#[derive(Debug)]
pub struct Shared<T>(Arc<Vec<T>>);

impl<T> Shared<T> {
    /// What makes two occurrences one object, as long as one of them lives.
    pub fn address(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T> From<Vec<T>> for Shared<T> {
    fn from(items: Vec<T>) -> Self {
        Shared(Arc::new(items))
    }
}

impl<T, const N: usize> From<[T; N]> for Shared<T> {
    fn from(items: [T; N]) -> Self {
        Vec::from(items).into()
    }
}

impl<T> FromIterator<T> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Vec::from_iter(items).into()
    }
}

/// The content of a mutable matrix.
#[derive(Clone, Debug)]
pub struct Matrix {
    pub rows: usize,
    pub columns: usize,
    pub entries: Entries,
}

#[derive(Clone, Debug)]
pub enum Entries {
    /// All cells, row by row.
    Dense(Vec<Expr>),
    /// The stored cells, by their number row by row, in increasing order.
    Sparse(Vec<(u64, Expr)>),
}

/// What a whole file holds.
#[derive(Clone, Debug)]
pub enum Values {
    Single(Value),
    Named(Vec<(String, Value)>),
}

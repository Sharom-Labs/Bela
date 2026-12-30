//! What a file can hold: expressions, and the Python containers and scalars
//! that a program keeps them in.

use std::sync::Arc;

use bela_core::Expr;
use bela_core::function::FunctionHead;
use num_bigint::BigInt;

/// One value. An `Arc` is one object: the same one twice is stored once and
/// comes back as one, and two equal ones stay two.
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
    Tuple(Arc<[Value]>),
    List(Arc<[Value]>),
    /// The items in the order of the dict.
    Dict(Arc<[(Value, Value)]>),
    Set(Arc<[Value]>),
    FrozenSet(Arc<[Value]>),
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

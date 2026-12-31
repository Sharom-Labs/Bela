//! Explicit-matrix methods (`sympy.matrices.matrixbase.MatrixBase` and
//! the dense and sparse classes' own versions).
//!
//! A receiver is read as an explicit matrix through the host
//! ([`Host::matrix`](crate::Host::matrix)); a matrix result takes the class
//! SymPy gives it ([`MatrixClass`]): the receiver's (`self._new(...)`),
//! or a fixed class where SymPy builds one. C has one matrix kind and sees
//! an `ImmutableDenseMatrix` expression either way.
//!
//! Mutation of a mutable matrix (`row_del` in place, `row_swap`, ...)
//! stays in the Python adapter (the design's object-model boundary).
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use std::sync::Arc;

use bela_core::matrix_data::Matrix;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kernel, Op, Param, Ty};
use crate::{MatrixClass, Value};

#[path = "protocols/applyfunc.rs"]
pub mod applyfunc;
#[path = "algorithms/banded.rs"]
pub mod banded;
#[path = "protocols/bridges.rs"]
pub mod bridges;
#[path = "construction/classmethods.rs"]
pub mod classmethods;
#[path = "construction/convenience5.rs"]
pub mod convenience5;
#[path = "algorithms/decompose.rs"]
pub mod decompose;
#[path = "construction/dense.rs"]
pub mod dense;
#[path = "algorithms/eigen.rs"]
pub mod eigen;
#[path = "construction/elementary.rs"]
pub mod elementary;
#[path = "protocols/elementwise.rs"]
pub mod elementwise;
#[path = "algorithms/elimination.rs"]
pub mod elimination;
#[path = "construction/entries5.rs"]
pub mod entries5;
#[path = "expressions/expressions.rs"]
pub mod expressions;
#[path = "expressions/functions.rs"]
pub mod functions;
#[path = "algorithms/graph5.rs"]
pub mod graph5;
pub(crate) mod minimize;
#[path = "protocols/index_keys.rs"]
pub mod index_keys;
#[path = "algorithms/inverse.rs"]
pub mod inverse;
#[path = "protocols/mixins.rs"]
pub mod mixins;
#[path = "expressions/more_expr.rs"]
pub mod more_expr;
#[path = "construction/mutable.rs"]
pub mod mutable;
pub mod native_arithmetic;
#[path = "construction/shape.rs"]
pub mod shape;
#[path = "protocols/slice7.rs"]
pub mod slice7;
#[path = "algorithms/solvers.rs"]
pub mod solvers;
#[path = "construction/sparse.rs"]
pub mod sparse;
#[path = "algorithms/subspaces.rs"]
pub mod subspaces;
#[path = "algorithms/vectors.rs"]
pub mod vectors;

pub use applyfunc::*;
pub use banded::*;
pub use bridges::*;
pub use classmethods::*;
pub use convenience5::*;
pub use decompose::*;
pub use dense::*;
pub use eigen::*;
pub use elementary::*;
pub use elementwise::*;
pub use elimination::{CallbackPolicy, DET, RANK, RREF};
pub use entries5::*;
pub use expressions::*;
pub use functions::*;
pub use graph5::*;
pub use index_keys::*;
pub use inverse::*;
pub use mixins::*;
pub use mutable::*;
pub use shape::*;
pub use solvers::*;
pub use sparse::*;
pub use subspaces::*;
pub use vectors::*;

/// A `MatrixBase` method (`MatrixBase.<name>`, SymPy's home in
/// `sympy.matrices.matrixbase`).
pub const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    result: Ty,
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "MatrixBase", params, result, k)
}

/// Declares `MatrixBase.<name>` statics.
macro_rules! matrix_method {
    ($stat:ident, $name:literal, $params:expr, $ret:expr, $kernel:ident) => {
        pub static $stat: crate::op::Op = super::method(
            concat!("MatrixBase.", $name),
            concat!("sympy.matrices.matrixbase.MatrixBase.", $name),
            $params,
            $ret,
            $kernel,
        );
    };
}
pub(crate) use matrix_method;

/// The receiver (parameter 0) as an explicit matrix.
pub fn recv(ctx: &Ctx<'_>, a: &Args) -> Result<Matrix> {
    ctx.host.matrix(&a.value(0))
}

/// A matrix of the receiver's class.
pub fn same(m: Matrix) -> Value {
    of(m, MatrixClass::Receiver)
}

/// A matrix of class `class`.
pub fn of(m: Matrix, class: MatrixClass) -> Value {
    matrix_owner::values::from_arc(Arc::new((m, class)))
}

/// Indices as Python `int`s.
pub fn ints(xs: impl IntoIterator<Item = usize>) -> Vec<Value> {
    xs.into_iter().map(|i| Value::int(i as i64)).collect()
}

/// An `Option<bool>` predicate result (`None` when undecided).
pub fn fuzzy(b: Option<bool>) -> Value {
    b.map_or(Value::None, Value::Bool)
}

/// Run the table operation `op` on `positional` and `keywords` (a kernel
/// calling another operation, as SymPy's methods call each other).
pub fn run_op(
    ctx: &Ctx<'_>,
    op: &'static Op,
    positional: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let a = crate::bind::bind(op, positional, keywords)?;
    op.run(ctx, &a)
}

/// `recv.<op>(*args, **kwargs)`: the receiver's own method when its class
/// overrides the operation, else the operation itself.
pub fn call_method(
    ctx: &Ctx<'_>,
    op: &'static Op,
    recv: Value,
    args: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let name = op.short_name();
    if !matrix_owner::get(&(recv)).is_some() && ctx.host.overrides(&recv, name) {
        let kw = keywords
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        return ctx.host.call_method(&recv, name, args, kw);
    }
    let mut pos = vec![recv];
    pos.extend(args);
    run_op(ctx, op, pos, keywords)
}

/// Whether an entry of `m` contains a `Float`.
pub fn has_float(m: &Matrix) -> bool {
    bela_core::traverse::post_order(&m.data)
        .iter()
        .any(|e| matches!(e.as_number(), Some(bela_core::Number::Float(_))))
}

/// A matrix result value's explicit matrix and class.
pub fn matrix_of(ctx: &Ctx<'_>, v: &Value) -> Result<Matrix> {
    match v {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let m = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            Ok(m.0.clone())
        }
        v => ctx.host.matrix(v),
    }
}

/// The `rows` x `cols` matrix of the entries `f(i, j)`.
pub fn build(
    rows: usize,
    cols: usize,
    mut f: impl FnMut(usize, usize) -> bela_core::Result<bela_core::Expr>,
) -> Result<Matrix> {
    let mut data = Vec::with_capacity(bela_core::matrix_data::entry_count(rows, cols)?);
    for i in 0..rows {
        for j in 0..cols {
            data.push(f(i, j)?);
        }
    }
    Ok(Matrix::new(rows, cols, data))
}

/// Whether `v` is an explicit matrix (`isinstance(v, MatrixBase)`; a
/// matrix expression such as `MatPow` is not one).
pub fn is_matrix_base(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Shared(object) => object
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        Value::Expr(e) => bela_matrices::expressions::is_explicit(e),
        Value::Foreign(_) => ctx.host.is_explicit_matrix(v),
        _ => false,
    }
}

pub mod medium_classof;
pub mod medium_copy;
pub mod medium_delete;
pub mod medium_dense_convert;
pub mod medium_equals;
pub mod medium_index_summation;
pub mod medium_inv_mod;
pub mod medium_iterators;
pub mod medium_normalforms;
pub mod medium_pow;
pub mod medium_print;
#[path = "expressions/refine5.rs"]
pub mod refine5;
#[path = "expressions/rules5.rs"]
pub mod rules5;
pub mod slice_normalize8;

//! Array expressions (`sympy.tensor.array.expressions`): symbolic arrays
//! and the operations on them, kept unevaluated in a canonical form.
//!
//! Every class is a `Compound::Ext` node of family `ARR_EXPR` with SymPy's arguments
//! (`ArraySymbol(Symbol('A'), Tuple(k, k))`, `ArrayContraction(expr,
//! Tuple(0, 1), ...)`, `PermuteDims(expr, Permutation(...))`, ...). The
//! constructors and SymPy's `_canonicalize` rules are ported here, so the
//! normal forms match SymPy's:
//!
//! - this module: the classes, construction of raw nodes, small helpers;
//! - [`shape`]: `get_rank`, `get_shape` and the subranks;
//! - [`perm`]: permutations as array forms, and their nodes;
//! - [`utils`]: index bookkeeping (`_push_indices_up`, ...);
//! - [`product`], [`add`], [`permute`], [`diagonal`], [`contraction`]:
//!   the constructors and canonicalization of each operation;
//! - [`editor`]: `_EditArrayContraction`, the editable form of a
//!   contraction of a tensor product;
//! - [`from_matrix`], [`to_matrix`]: the conversions between matrix and
//!   array expressions;
//! - [`derivative`]: `array_derive`, and the derivatives of matrix
//!   expressions by matrices built on it;
//! - [`from_indexed`], [`to_indexed`]: the conversions between indexed
//!   expressions and array expressions;
//! - [`elements`]: `ArraySymbol`, `ArrayElement`, `ZeroArray`, `OneArray`,
//!   `Reshape` and `ArrayElementwiseApplyFunc`.
//!
//! Ported from SymPy 1.14's `sympy/tensor/array/expressions/`, Copyright
//! (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod add;
mod coefficients;
pub mod contraction;
pub mod derivative;
pub mod diagonal;
pub mod editor;
pub mod elements;
pub mod explicit;
#[cfg(test)]
mod followup_tests;
pub mod from_indexed;
pub mod from_matrix;
pub mod perm;
pub mod permute;
pub mod product;
pub mod shape;
pub mod sum;
#[cfg(test)]
mod tests;
pub mod to_indexed;
pub mod to_matrix;
pub mod utils;

pub use shape::{get_rank, get_shape, subrank, subranks};
pub(crate) use bela_matrices::expressions::applyfunc::times;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

macro_rules! classes {
    ($($(#[$doc:meta])* $v:ident),* $(,)?) => {
        /// The classes of `sympy.tensor.array.expressions`.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum ArrClass {
            $($(#[$doc])* $v,)*
        }

        impl ArrClass {
            pub const ALL: &'static [ArrClass] = &[$(ArrClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self {
                    $(ArrClass::$v => stringify!($v),)*
                }
            }

            pub fn from_name(name: &str) -> Option<ArrClass> {
                match name {
                    $(stringify!($v) => Some(ArrClass::$v),)*
                    _ => None,
                }
            }
        }
    };
}

classes! {
    /// `ArraySymbol(Symbol(name), Tuple(*shape))`.
    ArraySymbol,
    /// `ArrayElement(name, Tuple(*indices))`.
    ArrayElement,
    /// `ZeroArray(*shape)`.
    ZeroArray,
    /// `OneArray(*shape)`.
    OneArray,
    /// `ArrayTensorProduct(*args)`.
    ArrayTensorProduct,
    /// `ArrayAdd(*args)`.
    ArrayAdd,
    /// `ArraySum(function, *limits)`, with ordinary limit binding.
    ArraySum,
    /// `PermuteDims(expr, permutation)`.
    PermuteDims,
    /// `ArrayDiagonal(expr, *Tuple(axes))`.
    ArrayDiagonal,
    /// `ArrayContraction(expr, *Tuple(axes))`.
    ArrayContraction,
    /// `ArrayElementwiseApplyFunc(Lambda, expr)`.
    ArrayElementwiseApplyFunc,
    /// `Reshape(expr, Tuple(*shape))`.
    Reshape,
    /// `TensorProduct(*args)` of `sympy.tensor.functions`: the tensor
    /// product of matrix expressions (and a coefficient).
    TensorProduct,
}

use ArrClass as A;

impl ArrClass {
    /// The SymPy module defining the class.
    pub fn module(self) -> &'static str {
        match self {
            A::TensorProduct => "sympy.tensor.functions",
            _ => "sympy.tensor.array.expressions.array_expressions",
        }
    }

    /// Whether instances are SymPy `Expr`s (`ArraySymbol`, `ArrayElement`,
    /// `ZeroArray` and `OneArray`); the others are `Basic`s.
    pub fn is_expr(self) -> bool {
        matches!(
            self,
            A::ArraySymbol
                | A::ArrayElement
                | A::ZeroArray
                | A::OneArray
                | A::ArraySum
                | A::TensorProduct
        )
    }

    /// Whether this is an `_ArrayExpr` (`ArraySymbol`, `ZeroArray`,
    /// `OneArray`).
    pub fn is_array_expr(self) -> bool {
        matches!(
            self,
            A::ArraySymbol | A::ZeroArray | A::OneArray | A::ArraySum
        )
    }

    /// Whether this is a `_CodegenArrayAbstract`: the operations.
    pub fn is_codegen(self) -> bool {
        !self.is_expr()
    }
}

/// The array-expression class of `e`.
pub fn class(e: &Expr) -> Option<ArrClass> {
    match e.node() {
        Node::Compound(k, _) => ArrClass::of(*k),
        _ => None,
    }
}

/// Whether `e` is of class `c`.
pub fn is(e: &Expr, c: ArrClass) -> bool {
    class(e) == Some(c)
}

/// `isinstance(e, _CodegenArrayAbstract)`.
pub fn is_codegen(e: &Expr) -> bool {
    class(e).is_some_and(ArrClass::is_codegen)
}

/// `isinstance(e, _ArrayExpr)`.
pub fn is_array_expr(e: &Expr) -> bool {
    class(e).is_some_and(ArrClass::is_array_expr)
}

/// `isinstance(e, MatrixExpr)` (explicit immutable matrices included).
pub fn is_matrix_expr(e: &Expr) -> bool {
    bela_matrices::expressions::is_matrix(e)
}

/// `isinstance(e, (ZeroArray, ZeroMatrix))`.
pub fn is_zero_array(e: &Expr) -> bool {
    is(e, A::ZeroArray) || bela_matrices::expressions::is(e, bela_matrices::MatClass::ZeroMatrix)
}

/// The head of `ArraySum`, its family registered (for `limits_new`).
pub fn sum_head() -> Compound {
    crate::install();
    A::ArraySum.head()
}

/// The node `c(*args)`, unevaluated and unchecked (`Basic.__new__`).
pub fn raw(ctx: &Context, c: ArrClass, args: Vec<Expr>) -> Expr {
    crate::install();
    ctx.intern(Node::Compound(c.head(), args.into()))
}

/// The `Tuple` of the integers `v`.
pub(crate) fn int_tuple(ctx: &Context, v: &[usize]) -> Result<Expr> {
    let items: Vec<Expr> = v.iter().map(|&i| ctx.int(i as i64)).collect();
    ctx.tuple(&items)
}

/// The integers of a `Tuple` of integers.
pub(crate) fn tuple_ints(e: &Expr) -> Result<Vec<usize>> {
    e.args().iter().map(to_usize).collect()
}

/// A nonnegative integer.
pub(crate) fn to_usize(e: &Expr) -> Result<usize> {
    bela_matrices::expressions::as_int(e)
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| Error::Type(format!("expected a nonnegative integer, not {e}")))
}

pub(crate) fn value_error(msg: impl Into<String>) -> Error {
    Error::InvalidArgument(msg.into())
}

/// `(a op b) == True` of a relational.
pub(crate) fn rel_true(c: Compound, a: &Expr, b: &Expr) -> bool {
    let ctx = a.context();
    ctx.relational(c, a, b)
        .is_ok_and(|r| matches!(r.node(), Node::Special(crate::expr::Special::True)))
}

/// The expression of a node of one of the operation classes: `expr`.
pub fn expr_of(e: &Expr) -> &Expr {
    match class(e) {
        Some(A::ArrayElementwiseApplyFunc) => &e.args()[1],
        _ => &e.args()[0],
    }
}

/// `contraction_indices` or `diagonal_indices`: the groups of axes of an
/// `ArrayContraction` or an `ArrayDiagonal`.
pub fn groups(e: &Expr) -> Result<Vec<Vec<usize>>> {
    e.args()[1..].iter().map(tuple_ints).collect()
}

/// The `Tuple`s of the groups of axes.
pub(crate) fn group_tuples(ctx: &Context, groups: &[Vec<usize>]) -> Result<Vec<Expr>> {
    groups.iter().map(|g| int_tuple(ctx, g)).collect()
}

/// `e.func(*args)`: the class's constructor, without canonicalization.
pub fn rebuild(ctx: &Context, c: ArrClass, args: Vec<Expr>) -> Result<Expr> {
    let arity = |n: usize| -> Result<()> {
        if args.len() != n {
            return Err(Error::Type(format!(
                "{}.__new__() takes {} positional arguments but {} were given",
                c.name(),
                n + 1,
                args.len() + 1
            )));
        }
        Ok(())
    };
    match c {
        A::ArraySymbol => {
            arity(2)?;
            elements::array_symbol(ctx, &args[0], args[1].args().to_vec())
        }
        A::ArrayElement => {
            arity(2)?;
            elements::array_element(ctx, &args[0], args[1].args().to_vec())
        }
        A::ZeroArray => elements::zero_array(ctx, args),
        A::OneArray => elements::one_array(ctx, args),
        A::ArrayTensorProduct => product::new(ctx, args, false),
        A::ArrayAdd => add::new(ctx, args, false),
        A::ArraySum => {
            let Some((function, limits)) = args.split_first() else {
                return Err(Error::Type("ArraySum requires a function".into()));
            };
            ctx.limits_new(crate::array_expr::sum_head(), function, limits, 1)
        }
        A::PermuteDims => {
            arity(2)?;
            permute::new(ctx, &args[0], &perm::af_of(&args[1])?, false)
        }
        A::ArrayDiagonal | A::ArrayContraction => {
            let Some((expr, rest)) = args.split_first() else {
                return Err(Error::Type(format!(
                    "{}.__new__() missing 1 required positional argument: 'expr'",
                    c.name()
                )));
            };
            let groups = rest.iter().map(tuple_ints).collect::<Result<Vec<_>>>()?;
            if c == A::ArrayDiagonal {
                diagonal::new(ctx, expr, groups, false, false)
            } else {
                contraction::new(ctx, expr, groups, false)
            }
        }
        A::ArrayElementwiseApplyFunc => {
            arity(2)?;
            elements::apply_func(ctx, &args[0], &args[1])
        }
        A::Reshape => {
            arity(2)?;
            elements::reshape(ctx, &args[0], args[1].args().to_vec())
        }
        A::TensorProduct => Ok(raw(ctx, c, args)),
    }
}

/// `e._canonicalize()` of an operation.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    match class(e) {
        Some(A::ArrayTensorProduct) => product::canonicalize(e),
        Some(A::ArrayAdd) => add::canonicalize(e),
        Some(A::PermuteDims) => permute::canonicalize(e),
        Some(A::ArrayDiagonal) => diagonal::canonicalize(e),
        Some(A::ArrayContraction) => contraction::canonicalize(e),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute '_canonicalize'",
            crate::order::class_name(e)
        ))),
    }
}

/// The class's own `doit` of a node whose arguments are done:
/// `func(*args)._canonicalize()` for the operations.
pub fn doit_node(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let c = class(e).expect("an array expression");
    match c {
        A::Reshape => elements::reshape_doit(e),
        A::ArraySum => sum::doit(e, true),
        A::ArrayElementwiseApplyFunc => canonicalize(e),
        A::ArrayDiagonal => diagonal::new(&ctx, &e.args()[0], groups(e)?, true, true),
        A::ArrayAdd => add::array_add(&ctx, e.args().to_vec()),
        _ if c.is_codegen() => canonicalize(&rebuild(&ctx, c, e.args().to_vec())?),
        _ => rebuild(&ctx, c, e.args().to_vec()),
    }
}

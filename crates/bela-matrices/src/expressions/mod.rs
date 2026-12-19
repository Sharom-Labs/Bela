//! Matrix expressions (`sympy.matrices.expressions`).
//!
//! Every matrix class is a [`Compound::Ext`] node with SymPy's arguments
//! (`MatrixSymbol(Str('A'), n, m)`, `MatAdd(*terms)`, `Inverse(A, -1)`,
//! ...), kept in the order given. Construction validates shapes as SymPy's
//! `__new__` does; `doit` canonicalizes.
//!
//! - [`shape`]: shapes, and SymPy's shape checks (`_shape.py`).
//! - [`matexpr`]: `MatrixSymbol`, `MatrixElement`, indexing and
//!   `as_explicit`.
//! - [`special`]: `Identity`, `ZeroMatrix`, `OneMatrix` and the shapeless
//!   `GenericIdentity` and `GenericZeroMatrix`.
//! - [`matadd`], [`matmul`], [`matpow`]: sums, products and powers (with
//!   `Inverse`), and their canonicalization rules.
//! - [`transpose`]: `Transpose`, `Adjoint` and conjugation.
//! - [`trace`], [`determinant`]: the scalar `Trace`, `Determinant` and
//!   `Permanent`.
//! - [`hadamard`], [`kronecker`], [`blockmatrix`], [`diagonal`],
//!   [`funcmatrix`], [`slice`]: the other classes.
//! - [`ops`]: the arithmetic operators (`A + B`, `x*A`, `A**2`, ...).
//! - [`doit`]: `doit` and the class dispatch of `_eval_transpose`,
//!   `_eval_inverse`, ...
//! - [`new`]: the class constructors, by name, for the bindings.
//!
//! Ported from SymPy 1.14's `sympy/matrices/expressions/`, Copyright (c)
//! SymPy Development Team, BSD-3-Clause (the rules).
#[allow(unused_imports)]
use bela_matrix::prelude::*;

pub mod applyfunc;
pub mod blockcollapse;
pub mod blockmatrix;
pub mod companion;
pub mod derivative;
pub mod determinant;
pub mod diagonal;
pub mod doit;
pub mod expand;
pub mod factorizations;
pub mod fourier;
pub mod funcmatrix;
pub mod hadamard;
pub mod kronecker;
pub mod matadd;
pub mod matexpr;
pub mod matmul;
pub mod matpow;
pub mod new;
pub mod ops;
pub mod permutation;
pub mod shape;
pub mod slice;
pub mod special;
pub mod trace;
pub mod transpose;

pub use shape::shape;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};

macro_rules! classes {
    ($($v:ident $(: $scalar:ident)?;)*) => {
        /// A SymPy matrix class (or a scalar class over matrices, such as
        /// `Trace`).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum MatClass { $($v,)* }

        #[allow(non_upper_case_globals)]
        pub mod heads {
            $(pub const $v: crate::Compound = super::MatClass::$v.head();)*
        }

        impl MatClass {
            pub const ALL: &'static [MatClass] = &[$(MatClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self { $(MatClass::$v => stringify!($v),)* }
            }

            /// The class of a SymPy class name.
            pub fn from_name(name: &str) -> Option<MatClass> {
                match name { $(stringify!($v) => Some(MatClass::$v),)* _ => None }
            }

            /// Whether instances are scalars (SymPy `Expr`s that are not
            /// `MatrixExpr`s): `MatrixElement`, `Trace`, ...
            pub const fn is_scalar(self) -> bool {
                match self { $(MatClass::$v => classes!(@scalar $($scalar)?),)* }
            }
        }
    };
    (@scalar scalar) => { true };
    (@scalar) => { false };
}

classes! {
    ImmutableDenseMatrix;
    ImmutableSparseMatrix;
    MatrixSymbol;
    Identity;
    GenericIdentity;
    ZeroMatrix;
    GenericZeroMatrix;
    OneMatrix;
    MatrixUnit;
    MatAdd;
    MatMul;
    MatPow;
    Inverse;
    Transpose;
    Adjoint;
    HadamardProduct;
    HadamardPower;
    KroneckerProduct;
    BlockMatrix;
    BlockDiagMatrix;
    DiagonalMatrix;
    DiagonalOf;
    DiagMatrix;
    FunctionMatrix;
    MatrixSlice;
    ElementwiseApplyFunction;
    DFT;
    IDFT;
    Factorization;
    LofLU;
    UofLU;
    LofCholesky;
    UofCholesky;
    QofQR;
    RofQR;
    EigenVectors;
    EigenValues;
    UofSVD;
    SofSVD;
    VofSVD;
    PermutationMatrix;
    MatrixPermute;
    CompanionMatrix;
    // `MatrixSolve(matrix, vector)` of `sympy.codegen.matrix_nodes` (a
    // `Token` too; see `crate::codegen`).
    MatrixSolve;
    MatrixElement: scalar;
    Trace: scalar;
    Determinant: scalar;
    Permanent: scalar;
    DotProduct: scalar;
}

impl MatClass {
    /// Whether instances are matrices (`is_Matrix`).
    pub const fn is_matrix(self) -> bool {
        !self.is_scalar()
    }

    /// Whether this is an explicit matrix (a `MatrixBase`).
    pub const fn is_explicit(self) -> bool {
        matches!(
            self,
            MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix
        )
    }

    /// SymPy's `class_key()`: `MatAdd` and `MatMul` are `Add` and `Mul`
    /// subclasses; the rest use `Basic.class_key`.
    pub fn class_key(self) -> (i64, i64) {
        match self {
            MatClass::MatAdd => (3, 1),
            MatClass::MatMul => (3, 0),
            _ => (5, 0),
        }
    }
}

/// The matrix class of `e`, if it is a matrix node.
/// A canonicalization rule of a matrix expression.
pub(crate) type Rule<'a> = &'a dyn Fn(&Expr) -> crate::error::Result<Expr>;

pub fn class(e: &Expr) -> Option<MatClass> {
    match e.node() {
        Node::Compound(k, _) => MatClass::of(*k),
        // MatrixSymbol subclasses retain their host class and native layout.
        // Basic.__new__ can also make malformed nodes; don't index those as
        // matrices (the normal inherited constructor validates its arguments).
        Node::Opaque(c, a) if a.len() == 3 => c
            .def()
            .matrix_class()
            .and_then(|h| MatClass::of(Compound::Ext(h))),
        _ => None,
    }
}

/// Whether `e` is a matrix (SymPy's `is_Matrix`): a matrix expression or an
/// explicit immutable matrix.
pub fn is_matrix(e: &Expr) -> bool {
    crate::matrix_node::is_matrix(e)
}

/// Whether `e` is a symbolic matrix expression (`is_MatrixExpr`), not an
/// explicit matrix.
pub fn is_matrix_expr(e: &Expr) -> bool {
    is_matrix(e) && !is_explicit(e)
}

/// Whether `e` is an explicit matrix (`isinstance(e, MatrixBase)`).
pub fn is_explicit(e: &Expr) -> bool {
    class(e).is_some_and(MatClass::is_explicit)
}

/// `str(e)` of a matrix in a message (`"... %s" % e`): an explicit matrix
/// on one line (`MatrixBase.__str__`), any other through the str printer.
pub(crate) fn py_str(e: &Expr) -> String {
    match crate::matrix_node::to_matrix(e) {
        Ok(m) if is_explicit(e) => e.context().matrix_str(&m),
        _ => bela_core::display::to_str(e),
    }
}

/// Whether `e` is of class `c`.
pub fn is(e: &Expr, c: MatClass) -> bool {
    class(e) == Some(c)
}

/// The node `c(*args)`, unevaluated and unchecked (`Basic.__new__`).
pub fn raw(ctx: &Context, c: MatClass, args: Vec<Expr>) -> Expr {
    super::install();
    ctx.intern(Node::Compound(c.head(), args.into()))
}

/// `e.is_square`: `True`, `False` or unknown.
pub fn is_square(e: &Expr) -> Result<Option<bool>> {
    if matches!(
        class(e),
        Some(MatClass::GenericIdentity | MatClass::Identity)
    ) {
        return Ok(Some(true));
    }
    let (r, c) = shape(e)?;
    if r.as_number().is_some() && c.as_number().is_some() {
        return Ok(Some(r == c));
    }
    Ok((r == c).then_some(true))
}

/// SymPy's `isinstance(x, (int, Integer))`.
pub fn as_int(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(crate::Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `DotProduct(a, b)`: two vectors of the same length.
pub fn dotproduct(ctx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    use crate::error::Error;
    for (k, v) in [(1, a), (2, b)] {
        if !is_matrix(v) {
            return Err(Error::Type(format!(
                "Argument {k} of DotProduct is not a matrix"
            )));
        }
    }
    let (sa, sb) = (shape(a)?, shape(b)?);
    for (k, s) in [(1, &sa), (2, &sb)] {
        if !s.0.is_one() && !s.1.is_one() {
            return Err(Error::Type(format!(
                "Argument {k} of DotProduct is not a vector"
            )));
        }
    }
    let set = |s: &(Expr, Expr)| {
        let mut v = vec![s.0.clone(), s.1.clone()];
        v.sort_unstable();
        v.dedup();
        v
    };
    if set(&sa) != set(&sb) {
        return Err(Error::Type(
            "DotProduct arguments are not the same length".into(),
        ));
    }
    Ok(raw(ctx, MatClass::DotProduct, vec![a.clone(), b.clone()]))
}

/// `DotProduct.doit()`: the one entry of the product of the vectors.
pub fn dotproduct_doit(e: &Expr) -> Result<Expr> {
    let (a, b) = (&e.args()[0], &e.args()[1]);
    let (sa, sb) = (shape(a)?, shape(b)?);
    let row = sa.0.is_one();
    let prod = if sa == sb {
        if row {
            ops::mul(a, &doit::transpose(b)?)?
        } else {
            ops::mul(&doit::transpose(a)?, b)?
        }
    } else if row {
        ops::mul(a, b)?
    } else {
        ops::mul(&doit::transpose(a)?, &doit::transpose(b)?)?
    };
    matexpr::getitem_flat(&prod, &e.context().zero())
}

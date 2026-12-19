//! The class constructors (`cls(*args)`), by class, as the bindings call
//! them; and the rebuild of a node with new arguments (`e.func(*args)`, as
//! `subs` and `xreplace` do).

use super::{MatClass, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// The arguments `cls(*args)` takes, besides the positional ones.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub evaluate: bool,
    pub check: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            evaluate: false,
            check: true,
        }
    }
}

fn arity(c: MatClass, args: &[Expr], n: std::ops::RangeInclusive<usize>) -> Result<()> {
    if !n.contains(&args.len()) {
        return Err(Error::Type(format!(
            "{}() takes {} positional arguments but {} were given",
            c.name(),
            n.end(),
            args.len()
        )));
    }
    Ok(())
}

/// `cls(*args, evaluate=..., check=...)`.
pub fn construct(ctx: &Context, c: MatClass, args: Vec<Expr>, o: Options) -> Result<Expr> {
    use MatClass::*;
    let a = &args;
    match c {
        MatrixSymbol => {
            arity(c, a, 3..=3)?;
            super::matexpr::symbol(ctx, &a[0], &a[1], &a[2])
        }
        MatrixElement => {
            arity(c, a, 3..=3)?;
            if !o.check {
                // `MatrixElement('A', i, j)`: a symbol as the parent.
                return Ok(raw(ctx, c, args));
            }
            super::matexpr::element(ctx, &a[0], &a[1], &a[2])
        }
        Identity => {
            arity(c, a, 1..=1)?;
            super::special::identity(ctx, &a[0])
        }
        ZeroMatrix => {
            arity(c, a, 2..=2)?;
            super::special::zero(ctx, &a[0], &a[1])
        }
        OneMatrix => {
            arity(c, a, 2..=2)?;
            super::special::one(ctx, &a[0], &a[1], o.evaluate)
        }
        MatrixUnit => {
            arity(c, a, 4..=4)?;
            Ok(super::special::unit(ctx, &a[0], &a[1], &a[2], &a[3]))
        }
        GenericIdentity => Ok(super::special::generic_identity(ctx)),
        GenericZeroMatrix => Ok(super::special::generic_zero(ctx)),
        MatAdd => {
            let e = super::matadd::new(ctx, args, o.check)?;
            if o.evaluate {
                super::matadd::canonicalize(&e)
            } else {
                Ok(e)
            }
        }
        MatMul => {
            let e = super::matmul::new(ctx, args, o.check)?;
            if o.evaluate {
                super::matmul::canonicalize(&e)
            } else {
                Ok(e)
            }
        }
        MatPow => {
            arity(c, a, 2..=2)?;
            let e = super::matpow::new(ctx, &a[0], &a[1])?;
            if o.evaluate {
                super::matpow::doit_shallow(&e)
            } else {
                Ok(e)
            }
        }
        Inverse => {
            arity(c, a, 1..=2)?;
            super::matpow::inverse(ctx, &a[0], a.get(1))
        }
        Transpose => {
            arity(c, a, 1..=1)?;
            Ok(super::transpose::transpose(ctx, &a[0]))
        }
        Adjoint => {
            arity(c, a, 1..=1)?;
            Ok(super::transpose::adjoint(ctx, &a[0]))
        }
        Trace => {
            arity(c, a, 1..=1)?;
            super::trace::new(ctx, &a[0])
        }
        Determinant => {
            arity(c, a, 1..=1)?;
            super::determinant::new(ctx, &a[0])
        }
        Permanent => {
            arity(c, a, 1..=1)?;
            super::determinant::permanent(ctx, &a[0])
        }
        HadamardProduct => super::hadamard::product(ctx, args, o.evaluate, o.check),
        HadamardPower => {
            arity(c, a, 2..=2)?;
            super::hadamard::power(ctx, &a[0], &a[1])
        }
        KroneckerProduct => super::kronecker::new(ctx, args, o.check),
        BlockDiagMatrix => super::blockmatrix::diag(ctx, args),
        DiagonalMatrix | DiagonalOf => {
            arity(c, a, 1..=1)?;
            Ok(raw(ctx, c, args))
        }
        CompanionMatrix => {
            arity(c, a, 1..=1)?;
            super::companion::new(ctx, &a[0])
        }
        PermutationMatrix => {
            arity(c, a, 1..=1)?;
            super::permutation::new(ctx, &a[0])
        }
        MatrixPermute => {
            arity(c, a, 2..=3)?;
            let axis = a.get(2).cloned().unwrap_or_else(|| ctx.zero());
            super::permutation::permute_new(ctx, &a[0], &a[1], &axis)
        }
        DFT | IDFT => {
            arity(c, a, 1..=1)?;
            super::fourier::new(ctx, &a[0], c == IDFT)
        }
        Factorization | LofLU | UofLU | LofCholesky | UofCholesky | QofQR | RofQR
        | EigenVectors | EigenValues | UofSVD | SofSVD | VofSVD => Ok(raw(ctx, c, args)),
        DiagMatrix => {
            arity(c, a, 1..=1)?;
            super::diagonal::diag_matrix(ctx, &a[0])
        }
        FunctionMatrix => {
            arity(c, a, 3..=3)?;
            super::funcmatrix::new(ctx, &a[0], &a[1], &a[2])
        }
        ElementwiseApplyFunction => {
            arity(c, a, 2..=2)?;
            super::applyfunc::new(ctx, &a[0], &a[1])
        }
        DotProduct => {
            arity(c, a, 2..=2)?;
            super::dotproduct(ctx, &a[0], &a[1])
        }
        // Built from their own inputs (rows of blocks, slices, entries) by
        // the bindings; as `func(*args)` they are rebuilt as they are.
        ImmutableDenseMatrix | ImmutableSparseMatrix | BlockMatrix | MatrixSlice | MatrixSolve => {
            Ok(raw(ctx, c, args))
        }
    }
}

/// `e.func(*args)` for a matrix node: the constructor, unevaluated.
pub fn rebuild(ctx: &Context, c: MatClass, args: Vec<Expr>) -> Result<Expr> {
    construct(ctx, c, args, Options::default())
}

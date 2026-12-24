//! `MatrixSymbol`, `MatrixElement`, indexing (`MatrixExpr.__getitem__`,
//! `_entry`) and `as_explicit` (`matexpr.py`).

use super::shape::check_dim;
use super::{MatClass, as_int, class, is_explicit, is_matrix, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::matrix_node as immutable;

/// `MatrixSymbol(name, n, m)`, `name` a `Str` (or any expression, as a
/// `Symbol` label).
pub fn symbol(ctx: &Context, name: &Expr, n: &Expr, m: &Expr) -> Result<Expr> {
    check_dim(m)?;
    check_dim(n)?;
    Ok(raw(
        ctx,
        MatClass::MatrixSymbol,
        vec![name.clone(), n.clone(), m.clone()],
    ))
}

/// `MatrixElement(parent, i, j)`: an explicit matrix with integer indices
/// gives the entry; otherwise the parent must be of `MatrixKind` (as a
/// product of numbers and a matrix is) and the indices valid.
pub fn element(ctx: &Context, parent: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    if is_explicit(parent) {
        if as_int(i).is_some() && as_int(j).is_some() {
            return getitem(parent, i, j);
        }
    } else if !is_matrix(parent) {
        if crate::kind::kind(parent) != crate::kind::Kind::Matrix {
            return Err(Error::Type(
                "First argument of MatrixElement should be a matrix".into(),
            ));
        }
        // No `valid_index` to check.
        return Ok(raw(
            ctx,
            MatClass::MatrixElement,
            vec![parent.clone(), i.clone(), j.clone()],
        ));
    }
    if valid_index(parent, i, j)? == Some(false) {
        return Err(Error::Index("indices out of range".into()));
    }
    Ok(raw(
        ctx,
        MatClass::MatrixElement,
        vec![parent.clone(), i.clone(), j.clone()],
    ))
}

/// Whether the relational `rel(a, b)` is known to be false.
fn known_false(ctx: &Context, k: Compound, a: &Expr, b: &Expr) -> Result<bool> {
    let r = ctx.relational(k, a, b)?;
    Ok(matches!(r.node(), Node::Special(Special::False)))
}

/// `e.valid_index(i, j)`: `Some(false)` when an index is known to be out
/// of range.
pub fn valid_index(e: &Expr, i: &Expr, j: &Expr) -> Result<Option<bool>> {
    let ctx = e.context();
    if super::is(e, MatClass::DiagonalOf) && super::diagonal::length(e)?.is_none() {
        // `self.rows is None`
        return Ok(Some(true));
    }
    let (rows, cols) = shape(e)?;
    let out = |x: &Expr, n: &Expr| -> Result<bool> {
        let neg = ctx.neg_(n);
        Ok(known_false(&ctx, Compound::GreaterThan, x, &neg)?
            || known_false(&ctx, Compound::StrictLessThan, x, n)?)
    };
    if out(i, &rows)? || out(j, &cols)? {
        return Ok(Some(false));
    }
    Ok(Some(true))
}

/// `e[i, j]` for scalar indices: the entry (`_entry`) when the indices are
/// valid, else `IndexError`.
pub fn getitem(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    super::matmul::without_dummy_generator(|| getitem_(e, i, j))
}

fn getitem_(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    if is_explicit(e) {
        return explicit_getitem(e, i, j);
    }
    if valid_index(e, i, j)? == Some(false) {
        return Err(Error::Index(format!("Invalid indices ({i}, {j})")));
    }
    entry(e, i, j)
}

/// `e[k]` for an integer `k`: row-major single indexing, which needs the
/// number of columns.
pub fn getitem_flat(e: &Expr, k: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let cols = if super::is(e, MatClass::DiagonalOf) {
        ctx.one()
    } else {
        shape(e)?.1
    };
    let Some(c) = as_int(&cols) else {
        return Err(Error::Index(
            "Single indexing is only supported when the number of columns is known.".into(),
        ));
    };
    let Some(kk) = as_int(k) else {
        return Err(Error::Index(
            "Only integers may be used when addressing the matrix with a single index.".into(),
        ));
    };
    if is_explicit(e) {
        let m = immutable::to_matrix(e)?;
        let n = (m.rows * m.cols) as i64;
        if kk < -n || kk >= n {
            return Err(Error::Index("index out of range".into()));
        }
        return Ok(m.data[kk.rem_euclid(n.max(1)) as usize].clone());
    }
    let (i, j) = (ctx.int(kk.div_euclid(c)), ctx.int(kk.rem_euclid(c)));
    if valid_index(e, &i, &j)? == Some(false) {
        return Err(Error::Index(format!("Invalid index {k}")));
    }
    entry(e, &i, &j)
}

/// `M[i, j]` of an explicit matrix: integer indices (negative ones count
/// from the end) give the entry; symbolic ones a `MatrixElement`.
fn explicit_getitem(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let m = immutable::to_matrix(e)?;
    let symbolic = |x: &Expr| !crate::assume::is_number(x);
    if symbolic(i) || symbolic(j) {
        let t = |k: Compound, a: &Expr, b: &Expr| -> Result<bool> {
            Ok(matches!(
                ctx.relational(k, a, b)?.node(),
                Node::Special(Special::True)
            ))
        };
        let (r, c) = (ctx.int(m.rows as i64), ctx.int(m.cols as i64));
        let zero = ctx.zero();
        if t(Compound::StrictLessThan, j, &zero)?
            || t(Compound::GreaterThan, j, &c)?
            || t(Compound::StrictLessThan, i, &zero)?
            || t(Compound::GreaterThan, i, &r)?
        {
            return Err(Error::InvalidArgument("index out of boundary".into()));
        }
        return Ok(raw(
            &ctx,
            MatClass::MatrixElement,
            vec![e.clone(), i.clone(), j.clone()],
        ));
    }
    let idx = |x: &Expr, n: usize| -> Result<usize> {
        let v = as_int(x).ok_or_else(|| Error::Index(format!("Invalid index a[{x}]")))?;
        let n = n as i64;
        if v < -n || v >= n {
            return Err(Error::Index(format!("Index out of range: a[{x}]")));
        }
        Ok(v.rem_euclid(n) as usize)
    };
    let (ii, jj) = (idx(i, m.rows)?, idx(j, m.cols)?);
    Ok(m.data[ii * m.cols + jj].clone())
}

/// `e._entry(i, j)`: the entry of a matrix expression.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    if crate::ext::operations::is_random_symbol(e) && crate::matrix_node::is_matrix(e) {
        return Ok(raw(
            &ctx,
            MatClass::MatrixElement,
            vec![e.clone(), i.clone(), j.clone()],
        ));
    }
    let Some(c) = class(e) else {
        return Err(Error::Type("not a matrix".into()));
    };
    match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            explicit_getitem(e, i, j)
        }
        MatClass::MatrixSymbol => Ok(raw(
            &ctx,
            MatClass::MatrixElement,
            vec![e.clone(), i.clone(), j.clone()],
        )),
        MatClass::Identity => super::special::identity_entry(&ctx, &a[0], i, j),
        MatClass::ZeroMatrix => Ok(ctx.zero()),
        MatClass::OneMatrix => Ok(ctx.one()),
        MatClass::MatrixUnit => super::special::unit_entry(e, i, j),
        MatClass::MatAdd => {
            let terms = a
                .iter()
                .map(|t| entry(t, i, j))
                .collect::<Result<Vec<_>>>()?;
            Ok(ctx.add_(terms))
        }
        MatClass::MatMul => super::matmul::entry(e, i, j),
        MatClass::MatPow | MatClass::Inverse => super::matpow::entry(e, i, j),
        MatClass::Transpose => entry(&a[0], j, i),
        MatClass::Adjoint => Ok(ctx.conjugate_(&entry(&a[0], j, i)?)),
        MatClass::HadamardProduct | MatClass::HadamardPower => super::hadamard::entry(e, i, j),
        MatClass::KroneckerProduct => super::kronecker::entry(e, i, j),
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::entry(e, i, j),
        MatClass::DiagonalMatrix | MatClass::DiagonalOf | MatClass::DiagMatrix => {
            super::diagonal::entry(e, i, j)
        }
        MatClass::FunctionMatrix => super::funcmatrix::entry(e, i, j),
        MatClass::DFT | MatClass::IDFT => super::fourier::entry(e, i, j, c == MatClass::IDFT),
        MatClass::PermutationMatrix => super::permutation::entry(e, i, j),
        MatClass::CompanionMatrix => super::companion::entry(e, i, j),
        MatClass::MatrixPermute => super::permutation::permute_entry(e, i, j),
        MatClass::MatrixSlice => super::slice::entry(e, i, j),
        MatClass::ElementwiseApplyFunction => super::applyfunc::entry(e, i, j),
        MatClass::GenericIdentity | MatClass::GenericZeroMatrix => Err(Error::Type(format!(
            "{} does not have a specified shape",
            c.name()
        ))),
        _ => Err(Error::NotImplemented(format!(
            "Indexing not implemented for {}",
            c.name()
        ))),
    }
}

/// Whether the shape has a dimension that is not an integer
/// (`_is_shape_symbolic`).
pub fn is_shape_symbolic(e: &Expr) -> Result<bool> {
    let (r, c) = shape(e)?;
    Ok(as_int(&r).is_none() || as_int(&c).is_none())
}

/// `e.as_explicit()`: the `ImmutableDenseMatrix` of the entries.
pub fn as_explicit(e: &Expr) -> Result<Expr> {
    if is_explicit(e) {
        return Ok(e.clone());
    }
    if is_shape_symbolic(e)? {
        return Err(Error::InvalidArgument(
            "Matrix with symbolic shape cannot be represented explicitly.".into(),
        ));
    }
    let ctx = e.context();
    let (r, c) = shape(e)?;
    let size = |n: &Expr| {
        as_int(n)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| Error::Overflow(format!("a matrix of {r} x {c} entries is too large")))
    };
    let (rows, cols) = (size(&r)?, size(&c)?);
    let entries = bela_core::matrix_data::entry_count(rows, cols)?;
    if super::is(e, MatClass::OneMatrix) {
        return immutable::new(&ctx, rows, cols, vec![ctx.one(); entries]);
    }
    if rows != 0 && cols != 0 {
        if let Some(explicit) = super::matpow::explicit_negative_power(e)? {
            return Ok(explicit);
        }
    }
    let mut data = Vec::with_capacity(entries);
    for i in 0..rows {
        for j in 0..cols {
            data.push(getitem(e, &ctx.int(i as i64), &ctx.int(j as i64))?);
        }
    }
    immutable::new(&ctx, rows, cols, data)
}

/// `MatrixElement.doit()`: index the (evaluated) parent.
pub fn element_doit(e: &Expr) -> Result<Expr> {
    let a = e.args();
    getitem(&a[0], &a[1], &a[2])
}

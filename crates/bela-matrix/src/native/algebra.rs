//! Matrix arithmetic, determinant and inverse as views over the shared
//! `bela-matrix` kernels (`docs/notes/matrix-home.md`): structured fast
//! paths only where they are trivial, otherwise the dense kernel, then
//! canonical storage again.
use super::*;
use crate::{
    DetMethod,
    prelude::{DetContext, DmContext, JordanContext},
};

fn same_shape(a: &Matrix, b: &Matrix, verb: &str) -> Result<()> {
    if (a.rows, a.cols) == (b.rows, b.cols) {
        Ok(())
    } else {
        Err(Error::Shape(format!(
            "cannot {verb} a {}x{} matrix and a {}x{} matrix",
            a.rows, a.cols, b.rows, b.cols
        )))
    }
}

fn square(view: &View<'_>, operation: &str) -> Result<usize> {
    if view.rows == view.cols {
        Ok(view.rows)
    } else {
        Err(Error::Shape(format!(
            "{operation} needs a square matrix, not {}x{}",
            view.rows, view.cols
        )))
    }
}

/// `A + B` (`subtract` false) or `A - B`.
pub fn add(c: &Context, a: &Expr, b: &Expr, subtract: bool) -> Result<Expr> {
    let (a, b) = (to_dense(c, a)?, to_dense(c, b)?);
    same_shape(&a, &b, if subtract { "subtract" } else { "add" })?;
    from_matrix(
        c,
        if subtract {
            c.matrix_sub(&a, &b)
        } else {
            c.matrix_add(&a, &b)
        },
    )
}

/// `-A`.
pub fn negate(c: &Context, a: &Expr) -> Result<Expr> {
    from_matrix(c, c.matrix_neg(&to_dense(c, a)?))
}

/// `A * B`, by the shared dense product.
pub fn multiply(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    let (a, b) = (to_dense(c, a)?, to_dense(c, b)?);
    if a.cols != b.rows {
        return Err(Error::Shape(format!(
            "cannot multiply a {}x{} matrix by a {}x{} matrix",
            a.rows, a.cols, b.rows, b.cols
        )));
    }
    from_matrix(c, c.matrix_mul(&a, &b))
}

/// Integer matrix powers; negative powers carry the same nonsingularity
/// condition as inversion, even on entries that subsequently simplify.
pub fn power(c: &Context, a: &Expr, n: i64) -> Result<Expr> {
    let view = View::new(c, a)?;
    square(&view, "power")?;
    let magnitude = usize::try_from(n.unsigned_abs())
        .ok()
        .filter(|n| i64::try_from(*n).is_ok())
        .ok_or_else(|| Error::Unsupported("matrix power is too large".into()))?;
    if n == -1 {
        return inverse(c, a);
    }
    let mut dense = to_dense(c, a)?;
    super::require_field_entries(&dense)?;
    let condition = if n < 0 {
        let condition = nonzero(c, &det(c, a)?)?;
        if condition == c.boolean(false) {
            return Err(Error::NonInvertible(
                "matrix is singular: its determinant is 0".into(),
            ));
        }
        dense = c.matrix_inv(&dense)?;
        condition
    } else {
        c.boolean(true)
    };
    let mut powered = c.matrix_int_pow(&dense, magnitude)?;
    if condition != c.boolean(true) {
        for entry in &mut powered.data {
            *entry = guard_entry(c, entry, &condition)?;
        }
    }
    from_matrix(c, powered)
}

/// `k * A` (`scalar_first`) or `A * k` for a scalar `k`; the order matters
/// only for noncommutative scalars.
pub fn scale(c: &Context, k: &Expr, a: &Expr, scalar_first: bool) -> Result<Expr> {
    scalar(c, k)?;
    let a = to_dense(c, a)?;
    from_matrix(c, c.matrix_scalar_mul(&a, k, scalar_first))
}

/// A provably zero value becomes a literal 0, so `A.det() == 0` is right
/// whenever zero is decidable.
fn normalized(c: &Context, value: Expr) -> Expr {
    if ask(&value, Fact::Zero) == Some(true) {
        c.zero()
    } else {
        value
    }
}

/// `A.det()`, expanded. Diagonal storage multiplies its diagonal; other
/// storage goes through the shared kernel.
pub fn det(c: &Context, a: &Expr) -> Result<Expr> {
    let view = View::new(c, a)?;
    let n = square(&view, "det")?;
    let value = match view.storage {
        _ if n == 0 => c.one(),
        Storage::UniformDiagonal(x) => {
            let n = i64::try_from(n).map_err(|_| Error::Shape("matrix too large".into()))?;
            c.pow(x, &c.int(n))?
        }
        Storage::Diagonal(xs) => c.mul(xs.iter().cloned())?,
        _ => c.matrix_det(&to_dense(c, a)?, DetMethod::Berkowitz)?,
    };
    Ok(normalized(c, value))
}

/// `A.inverse()`. Raises when A is provably singular; when det(A) ≠ 0 is
/// undecided, every entry carries that condition, so the result is defined
/// exactly where A is invertible.
pub fn inverse(c: &Context, a: &Expr) -> Result<Expr> {
    let view = View::new(c, a)?;
    let n = square(&view, "inverse")?;
    let condition = nonzero(c, &det(c, a)?)?;
    if condition == c.boolean(false) {
        return Err(Error::NonInvertible(
            "matrix is singular: its determinant is 0".into(),
        ));
    }
    let inverse = match view.storage {
        _ if n == 0 => Matrix::new(0, 0, vec![]),
        Storage::UniformDiagonal(x) if condition == c.boolean(true) => {
            return diagonal_payload(c, n, n, c.pow(x, &c.int(-1))?);
        }
        Storage::Diagonal(xs) => {
            let mut m = Matrix::zeros(c, n, n);
            for (i, x) in xs.iter().enumerate() {
                m.set(i, i, c.pow(x, &c.int(-1))?);
            }
            m
        }
        _ => c.matrix_inv(&to_dense(c, a)?)?,
    };
    if condition == c.boolean(true) {
        return from_matrix(c, inverse);
    }
    let Matrix { rows, cols, data } = inverse;
    let data = data
        .iter()
        .map(|entry| super::symbolic::guard(c, entry, &condition))
        .collect::<Result<Vec<_>>>()?;
    from_matrix(c, Matrix::new(rows, cols, data))
}

/// `A.trace()`: the sum of the diagonal of a square matrix.
pub fn trace(c: &Context, a: &Expr) -> Result<Expr> {
    let view = View::new(c, a)?;
    let n = square(&view, "trace")?;
    match view.storage {
        _ if n == 0 => Ok(c.zero()),
        Storage::UniformDiagonal(x) => {
            let n = i64::try_from(n).map_err(|_| Error::Shape("matrix too large".into()))?;
            c.mul([c.int(n), x.clone()])
        }
        Storage::Diagonal(xs) => c.add(xs.iter().cloned()),
        _ => c.add((0..n).map(|i| view.get(c, i, i))),
    }
}

/// `A.adjugate()`: the transposed cofactor matrix, by the shared kernel.
pub fn adjugate(c: &Context, a: &Expr) -> Result<Expr> {
    let view = View::new(c, a)?;
    square(&view, "adjugate")?;
    let adjugate = c.matrix_adjugate(&to_dense(c, a)?, DetMethod::Berkowitz)?;
    from_matrix(c, adjugate)
}

/// `A.is_invertible()`, three-valued: a non-square matrix is not; diagonal
/// storage asks about each diagonal entry; otherwise whether det(A) ≠ 0 is
/// decided. `None` means undecided.
pub fn is_invertible(c: &Context, a: &Expr) -> Result<Option<bool>> {
    let view = View::new(c, a)?;
    if view.rows != view.cols {
        return Ok(Some(false));
    }
    let entries: &[Expr] = match view.storage {
        _ if view.rows == 0 => return Ok(Some(true)),
        Storage::UniformDiagonal(x) => std::slice::from_ref(x),
        Storage::Diagonal(xs) => xs,
        _ => {
            let condition = nonzero(c, &det(c, a)?)?;
            return Ok(decided(c, &condition));
        }
    };
    let mut answer = Some(true);
    for x in entries {
        match ask(x, Fact::Zero) {
            Some(true) => return Ok(Some(false)),
            Some(false) => {}
            None => answer = None,
        }
    }
    Ok(answer)
}

fn decided(c: &Context, condition: &Expr) -> Option<bool> {
    if *condition == c.boolean(true) {
        Some(true)
    } else if *condition == c.boolean(false) {
        Some(false)
    } else {
        None
    }
}

/// Induced 1-, 2- or infinity norm of the linear map represented by A.
/// The dialect kernel treats single rows and columns as vectors; map the
/// induced endpoint orders to the corresponding vector norm in that case.
pub fn norm(c: &Context, a: &Expr, p: &Expr) -> Result<Expr> {
    use crate::prelude::AnalyticContext;
    use bela_core::Special;
    c.check_owned(p)?;
    let one = c.one();
    let two = c.int(2);
    let infinity = c.special(Special::Infinity);
    if p != &one && p != &two && p != &infinity {
        return Err(Error::InvalidArgument(
            "matrix norm expects p=1, p=2 or p=infinity".into(),
        ));
    }
    let a = to_dense(c, a)?;
    super::require_field_entries(&a)?;
    if a.rows == 0 || a.cols == 0 {
        return Ok(c.zero());
    }
    let order = if a.rows == 1 && a.cols != 1 && p == &one {
        &infinity
    } else if a.rows == 1 && p == &infinity {
        &one
    } else {
        p
    };
    Ok(c.matrix_norm(&a, Some(order))?)
}

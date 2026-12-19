//! Factorizations of a native view, using the dense algorithms underneath.
use super::{Context, Error, Expr, Result, from_matrix, guard_entry, to_dense};
use crate::DetMethod;
use crate::prelude::{DecomposeContext, DetContext, VectorsContext};
use bela_core::Compound;
use bela_core::assume::{Fact, ask};

/// The lower triangular factor L with A = L Lᴴ. Sylvester's criterion
/// supplies the exact requirements before calling the Cholesky kernel.
pub fn cholesky(c: &Context, a: &Expr) -> Result<Expr> {
    let a = to_dense(c, a)?;
    super::require_field_entries(&a)?;
    if !a.is_square() {
        return Err(Error::Shape("cholesky needs a square matrix".into()));
    }
    let h = c.matrix_adjoint_checked(&a)?;
    let mut conditions = vec![];
    for i in 0..a.rows {
        for j in 0..=i {
            let x = a.get(i, j);
            let y = h.get(i, j);
            match ask(&c.sub(x, y)?, Fact::Zero) {
                Some(true) => {}
                Some(false) => {
                    return Err(Error::InvalidArgument(
                        "cholesky requires a Hermitian matrix".into(),
                    ));
                }
                None => conditions.push(c.relational(Compound::Equality, x, y)?),
            }
        }
        let minor = c.matrix_det(&a.block(0, i + 1, 0, i + 1), DetMethod::Berkowitz)?;
        match ask(&minor, Fact::Positive) {
            Some(true) => {}
            Some(false) if ask(&minor, Fact::Real) == Some(true) => {
                return Err(Error::InvalidArgument(
                    "cholesky requires positive definiteness".into(),
                ));
            }
            _ => conditions.push(c.relational(Compound::StrictGreaterThan, &minor, &c.zero())?),
        }
    }
    let condition = c.and_or(true, conditions)?;
    if condition == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "cholesky requires positive definiteness".into(),
        ));
    }
    let mut lower = c.matrix_cholesky(&a, true)?;
    if condition != c.boolean(true) {
        for value in &mut lower.data {
            *value = guard_entry(c, value, &condition)?;
        }
    }
    from_matrix(c, lower)
}

/// A single exact QR chart. The general symbolic kernel chooses generic
/// pivots; decline until its parameter cases can be returned instead.
pub fn qr(c: &Context, a: &Expr) -> Result<Expr> {
    use crate::prelude::SolveContext;
    let a = exact_rational(c, a, "qr")?;
    let (q, r) = c.matrix_qr(&a, true)?;
    super::factor_result(
        c,
        super::Head::QrFactors,
        vec![from_matrix(c, q)?, from_matrix(c, r)?],
    )
}

pub(super) fn exact_rational(c: &Context, a: &Expr, operation: &str) -> Result<crate::Matrix> {
    use bela_core::Number;
    let a = to_dense(c, a)?;
    if !a.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }) {
        return Err(Error::Unsupported(format!(
            "{operation} currently needs exact rational entries; parameter cases are not yet supported"
        )));
    }
    Ok(a)
}

/// Pivoted LU of an exact rational matrix, with P A = L U.
pub fn lu(c: &Context, a: &Expr) -> Result<Expr> {
    let a = exact_rational(c, a, "lu")?;
    if a.rows.saturating_mul(a.rows) > super::MAX_ENTRIES {
        return Err(Error::Unsupported(
            "LU permutation is too large to materialize".into(),
        ));
    }
    let (packed, swaps) = c.lu_decomposition_simple(&a, false)?;
    let (lower, upper) = crate::split_lu(c, &packed);
    let mut permutation = crate::Matrix::eye(c, a.rows);
    for (i, j) in swaps {
        permutation.swap_rows(i, j);
    }
    super::factor_result(
        c,
        super::Head::LuFactors,
        vec![
            from_matrix(c, lower)?,
            from_matrix(c, upper)?,
            from_matrix(c, permutation)?,
        ],
    )
}

/// P and D with A P = P D. `None` means a complete eigenspace computation
/// proved that there are not enough eigenvectors.
pub fn diagonalize(c: &Context, a: &Expr) -> Result<Option<Expr>> {
    use crate::{Matrix, Structure, prelude::PredicatesContext};
    let dense = to_dense(c, a)?;
    super::require_field_entries(&dense)?;
    if !dense.is_square() {
        return Err(Error::Shape("diagonalize needs a square matrix".into()));
    }
    if c.matrix_structure(&dense, Structure::Diagonal) == Some(true) {
        return super::factor_result(
            c,
            super::Head::DiagonalFactors,
            vec![from_matrix(c, Matrix::eye(c, dense.rows))?, a.clone()],
        )
        .map(Some);
    }
    let dense = exact_rational(c, a, "diagonalize")?;
    let n = dense.rows;
    let eigenspaces = super::spectral::exact_eigenvectors(c, &dense)?;
    if eigenspaces
        .iter()
        .map(|(_, _, basis)| basis.len())
        .sum::<usize>()
        != n
    {
        return Ok(None);
    }
    let mut vectors = Matrix::zeros(c, n, n);
    let mut diagonal = Matrix::zeros(c, n, n);
    let mut col = 0;
    for (value, _, basis) in eigenspaces {
        for v in basis {
            for row in 0..n {
                vectors.set(row, col, v.get(row, 0).clone());
            }
            diagonal.set(col, col, value.clone());
            col += 1;
        }
    }
    super::factor_result(
        c,
        super::Head::DiagonalFactors,
        vec![from_matrix(c, vectors)?, from_matrix(c, diagonal)?],
    )
    .map(Some)
}

/// A change of basis P and Jordan form J, with A P = P J.
pub fn jordan_form(c: &Context, a: &Expr) -> Result<Expr> {
    use crate::{
        Matrix, Structure,
        prelude::{JordanContext, PredicatesContext},
    };
    let dense = to_dense(c, a)?;
    super::require_field_entries(&dense)?;
    if !dense.is_square() {
        return Err(Error::Shape("jordan_form needs a square matrix".into()));
    }
    let (p, j) = if c.matrix_structure(&dense, Structure::Diagonal) == Some(true) {
        (Matrix::eye(c, dense.rows), dense)
    } else {
        let dense = exact_rational(c, a, "jordan_form")?;
        let (p, j) = c.matrix_jordan_form(&dense, true)?;
        (
            p.ok_or_else(|| {
                Error::Unsupported("Jordan kernel returned no change of basis".into())
            })?,
            j,
        )
    };
    super::factor_result(
        c,
        super::Head::JordanFactors,
        vec![from_matrix(c, p)?, from_matrix(c, j)?],
    )
}

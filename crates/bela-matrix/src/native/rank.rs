//! Exact rank. The ordinary rational case uses elimination; nonconstant
//! rank is expressed by the vanishing and nonvanishing of minors.
use super::{Context, Expr, Number, Result, nonzero, to_dense};
use crate::{
    DetMethod, Matrix,
    prelude::{DetContext, ReduceContext},
};

/// Rank, possibly a Piecewise expression. `charge` bounds the work of
/// exploring minors; it is never used to accept a partially explored rank.
pub fn rank(c: &Context, a: &Expr, mut charge: impl FnMut() -> Result<()>) -> Result<Expr> {
    let a = to_dense(c, a)?;
    super::require_field_entries(&a)?;
    charge()?;
    if a.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }) {
        let rank = c.matrix_rank(&a)?;
        charge()?;
        return Ok(c.int(rank as i64));
    }
    let mut cases = vec![];
    for size in (1..=a.rows.min(a.cols)).rev() {
        let condition = has_minor(c, &a, size, &mut charge)?;
        if condition == c.boolean(false) {
            continue;
        }
        let value = c.int(size as i64);
        if cases.is_empty() && condition == c.boolean(true) {
            return Ok(value);
        }
        let decided = condition == c.boolean(true);
        cases.push((value, condition));
        if decided {
            return Ok(c.piecewise(cases, true));
        }
    }
    if cases.is_empty() {
        return Ok(c.zero());
    }
    cases.push((c.zero(), c.boolean(true)));
    Ok(c.piecewise(cases, true))
}

fn has_minor(
    c: &Context,
    a: &Matrix,
    size: usize,
    charge: &mut impl FnMut() -> Result<()>,
) -> Result<Expr> {
    let mut rows: Vec<_> = (0..size).collect();
    let mut cols = rows.clone();
    let mut conditions = vec![];
    loop {
        charge()?;
        let det = c.matrix_det(&a.submatrix(&rows, &cols), DetMethod::Berkowitz)?;
        let condition = nonzero(c, &det)?;
        if condition == c.boolean(true) {
            return Ok(condition);
        }
        if condition != c.boolean(false) {
            conditions.push(condition);
        }
        if !advance(&mut cols, a.cols) {
            if !advance(&mut rows, a.rows) {
                break;
            }
            cols.iter_mut().enumerate().for_each(|(i, col)| *col = i);
        }
    }
    charge()?;
    c.and_or(false, conditions)
}

fn advance(indices: &mut [usize], end: usize) -> bool {
    let k = indices.len();
    for i in (0..k).rev() {
        if indices[i] < end - k + i {
            indices[i] += 1;
            for j in i + 1..k {
                indices[j] = indices[j - 1] + 1;
            }
            return true;
        }
    }
    false
}

/// Exact reduced row echelon form and zero-based pivot columns.
pub fn row_reduce(c: &Context, a: &Expr) -> Result<Expr> {
    let a = super::factors::exact_rational(c, a, "row_reduce")?;
    let (reduced, pivots) = c.matrix_rref(&a, true)?;
    Ok(super::make(
        c,
        super::Head::RowReduction,
        vec![
            super::from_matrix(c, reduced)?,
            c.tuple_(pivots.into_iter().map(|p| c.int(p as i64)).collect()),
        ],
    ))
}

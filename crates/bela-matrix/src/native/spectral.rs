//! Spectral operations of the native view over the shared matrix kernels.
use super::{Context, Error, Expr, Node, Result, to_dense};
use crate::prelude::DmContext;
use bela_polytools::prelude::PolyFactorizationContext as _;

/// det(x I - A), as a polynomial expression in a fresh indeterminate.
pub fn characteristic_polynomial(c: &Context, a: &Expr, x: &Expr) -> Result<Expr> {
    let a = polynomial_input(c, a, x)?;
    Ok(c.poly_as_expr(&c.matrix_charpoly_poly(&a, x)?))
}

fn polynomial_input(c: &Context, a: &Expr, x: &Expr) -> Result<crate::Matrix> {
    c.check_owned(x)?;
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(Error::Type(
            "expected a symbol for the polynomial variable".into(),
        ));
    }
    let a = to_dense(c, a)?;
    super::require_field_entries(&a)?;
    if a.data.iter().any(|entry| c.free_symbols(entry).contains(x)) {
        return Err(Error::InvalidArgument(
            "the polynomial variable must not occur in the matrix entries".into(),
        ));
    }
    Ok(a)
}

/// The first monic relation among I, A, ..., A^n is the minimal polynomial.
/// The shared exact echelon kernel finds that relation over QQ. In other
/// domains we do not assume the generic rank at a parameter specialization.
pub fn minimal_polynomial(c: &Context, a: &Expr, x: &Expr) -> Result<Expr> {
    use crate::{Matrix, prelude::ReduceContext};
    use bela_core::Number;
    let a = polynomial_input(c, a, x)?;
    if !a.is_square() {
        return Err(Error::Shape(
            "minimal_polynomial needs a square matrix".into(),
        ));
    }
    if !a.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }) {
        return Err(Error::Unsupported(
            "minimal polynomial currently needs exact rational entries".into(),
        ));
    }
    if a.rows == 0 {
        return Ok(c.one());
    }
    if a.data.len().saturating_mul(a.rows + 1) > super::MAX_ENTRIES {
        return Err(Error::Unsupported(
            "minimal polynomial Krylov system is too large".into(),
        ));
    }
    let mut powers = vec![Matrix::eye(c, a.rows)];
    for degree in 1..=a.rows {
        let next = c.matrix_mul(powers.last().expect("contains identity"), &a);
        powers.push(next);
        let augmented = Matrix::new(
            a.data.len(),
            degree + 1,
            (0..a.data.len())
                .flat_map(|i| powers.iter().map(move |p| p.data[i].clone()))
                .collect(),
        );
        let (reduced, pivots) = c.matrix_rref(&augmented, true)?;
        if pivots.len() != degree {
            continue;
        }
        let mut coefficients = Vec::with_capacity(degree + 1);
        for i in 0..degree {
            coefficients.push(c.neg(reduced.get(i, degree))?);
        }
        coefficients.push(c.one());
        let mut expression = c.zero();
        for coefficient in coefficients.iter().rev() {
            expression = c.add([c.mul([expression, x.clone()])?, coefficient.clone()])?;
        }
        return c.expand(&expression);
    }
    Err(Error::Unsupported(
        "could not certify the minimal polynomial".into(),
    ))
}

/// Complete eigenvalues and their algebraic multiplicities. The triangular
/// case needs no root solver; a symbolic equality between distinct diagonal
/// entries is not silently treated as a generic distinct-eigenvalue case.
pub fn eigenvalues(c: &Context, a: &Expr) -> Result<Vec<(Expr, usize)>> {
    use crate::{
        Eigenvals, Structure,
        prelude::{JordanContext, PredicatesContext},
    };
    use bela_core::Number;
    use bela_core::assume::{Fact, ask};
    let a = to_dense(c, a)?;
    super::require_field_entries(&a)?;
    if !a.is_square() {
        return Err(Error::Shape("eigenvalues needs a square matrix".into()));
    }
    if a.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }) {
        let Eigenvals::Dict(values) =
            c.matrix_eigenvals(&a, false, true, false, Default::default())?
        else {
            unreachable!("requested multiplicities");
        };
        return Ok(values);
    }
    if c.matrix_structure(&a, Structure::Upper) != Some(true)
        && c.matrix_structure(&a, Structure::Lower) != Some(true)
    {
        return Err(Error::Unsupported(
            "eigenvalues currently need exact rational entries or a provably triangular matrix"
                .into(),
        ));
    }
    let mut result: Vec<(Expr, usize)> = Vec::new();
    for i in 0..a.rows {
        let value = a.get(i, i);
        let mut found = false;
        for (other, count) in &mut result {
            match ask(&c.sub(value, other)?, Fact::Zero) {
                Some(true) => {
                    *count += 1;
                    found = true;
                    break;
                }
                Some(false) => {}
                None => {
                    return Err(Error::Unsupported(
                        "eigenvalue multiplicities depend on undecided equality".into(),
                    ));
                }
            }
        }
        if !found {
            result.push((value.clone(), 1));
        }
    }
    result.sort_by_cached_key(|(value, _)| bela_core::order::sort_key(value));
    Ok(result)
}

pub(super) fn exact_eigenvectors(c: &Context, a: &crate::Matrix) -> Result<Vec<crate::Eigenvect>> {
    use crate::prelude::JordanContext;
    let eigenspaces = c.matrix_eigenvects(a)?;
    if eigenspaces.iter().map(|(_, m, _)| m).sum::<usize>() != a.rows {
        return Err(Error::Unsupported(
            "the exact eigenspaces are incomplete".into(),
        ));
    }
    Ok(eigenspaces)
}

/// Whether the matrix has a complete basis of eigenvectors. A diagonal
/// matrix needs no eigenvalue computation, even with symbolic entries.
pub fn is_diagonalizable(c: &Context, a: &Expr) -> Result<Option<bool>> {
    use crate::{Structure, prelude::PredicatesContext};
    let dense = to_dense(c, a)?;
    super::require_field_entries(&dense)?;
    if !dense.is_square() {
        return Ok(Some(false));
    }
    if c.matrix_structure(&dense, Structure::Diagonal) == Some(true) {
        return Ok(Some(true));
    }
    match super::factors::exact_rational(c, a, "is_diagonalizable")
        .and_then(|a| exact_eigenvectors(c, &a))
    {
        Ok(spaces) => Ok(Some(
            spaces
                .iter()
                .map(|(_, _, basis)| basis.len())
                .sum::<usize>()
                == dense.rows,
        )),
        Err(Error::Unsupported(_) | Error::NotImplemented(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

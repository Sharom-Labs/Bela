//! Subspace data from the shared exact reduction kernels. Coordinates stay
//! here; the native operation adapter makes the public vectors.
use super::{Context, Error, Expr, Head, Result, from_matrix, make, parts, to_dense};
use crate::{Matrix, prelude::ReduceContext};
use bela_core::{Compound, Node};

pub struct Space {
    pub basis: Vec<Vec<Expr>>,
    // A vector belongs precisely if its coordinates satisfy B v = 0.
    equations: Matrix,
}

impl Space {
    pub fn with_basis(self, c: &Context, vectors: Vec<Expr>) -> Result<Expr> {
        Ok(make(
            c,
            Head::Subspace,
            vec![c.tuple_(vectors), from_matrix(c, self.equations)?],
        ))
    }
}

pub fn null_space(c: &Context, a: &Expr) -> Result<Space> {
    let a = super::factors::exact_rational(c, a, "null_space")?;
    Ok(Space {
        basis: c
            .matrix_nullspace(&a)?
            .into_iter()
            .map(|v| v.data)
            .collect(),
        equations: a,
    })
}

pub fn basis(e: &Expr) -> Option<&[Expr]> {
    match parts(e)? {
        (Head::Subspace, [basis, _]) | (Head::Eigenspace, [basis, _, _, _])
            if matches!(basis.node(), Node::Compound(Compound::Tuple, _)) =>
        {
            Some(basis.args())
        }
        _ => None,
    }
}

pub fn space_contains(c: &Context, space: &Expr, coords: Vec<Expr>) -> Result<Expr> {
    let equations = match parts(space) {
        Some((Head::Subspace, [_, equations]) | (Head::Eigenspace, [_, equations, _, _])) => {
            equations
        }
        _ => return Err(Error::Type("expected a native subspace".into())),
    };
    let equations = to_dense(c, equations)?;
    if equations.cols != coords.len() {
        return Err(Error::Shape(
            "vector does not have the subspace's ambient dimension".into(),
        ));
    }
    let vector = Matrix::new(coords.len(), 1, coords);
    let values = c.matrix_mul(&equations, &vector);
    let equalities = values
        .data
        .iter()
        .map(|e| c.relational(Compound::Equality, e, &c.zero()))
        .collect::<Result<Vec<_>>>()?;
    c.and_or(true, equalities)
}

pub fn column_space(c: &Context, a: &Expr) -> Result<Space> {
    let a = super::factors::exact_rational(c, a, "column_space")?;
    let basis = c
        .matrix_columnspace(&a)?
        .into_iter()
        .map(|v| v.data)
        .collect();
    span(c, a.rows, basis)
}

// Put the spanning vectors in rows; their annihilator gives the equations
// for the same vector space, without invoking elimination on query symbols.
fn span(c: &Context, ambient: usize, basis: Vec<Vec<Expr>>) -> Result<Space> {
    let equations = if basis.is_empty() {
        if ambient.saturating_mul(ambient) > super::MAX_ENTRIES {
            return Err(Error::Unsupported(
                "subspace equations are too large to materialize".into(),
            ));
        }
        Matrix::eye(c, ambient)
    } else {
        let rows = Matrix::new(
            basis.len(),
            ambient,
            basis.iter().flatten().cloned().collect(),
        );
        let annihilator = c.matrix_nullspace(&rows)?;
        Matrix::new(
            annihilator.len(),
            ambient,
            annihilator.into_iter().flat_map(|v| v.data).collect(),
        )
    };
    Ok(Space { basis, equations })
}

pub fn row_space(c: &Context, a: &Expr) -> Result<Space> {
    let a = super::factors::exact_rational(c, a, "row_space")?;
    let basis = c.matrix_rowspace(&a)?.into_iter().map(|v| v.data).collect();
    span(c, a.cols, basis)
}

pub struct Eigenspace {
    pub eigenvalue: Expr,
    pub multiplicity: usize,
    pub space: Space,
}

impl Eigenspace {
    pub fn with_basis(self, c: &Context, vectors: Vec<Expr>) -> Result<Expr> {
        Ok(make(
            c,
            Head::Eigenspace,
            vec![
                c.tuple_(vectors),
                from_matrix(c, self.space.equations)?,
                self.eigenvalue,
                c.int(self.multiplicity as i64),
            ],
        ))
    }
}

pub fn eigenspaces(c: &Context, a: &Expr) -> Result<Vec<Eigenspace>> {
    let a = super::factors::exact_rational(c, a, "eigenvectors")?;
    if !a.is_square() {
        return Err(Error::Shape("eigenvectors needs a square matrix".into()));
    }
    super::spectral::exact_eigenvectors(c, &a)?
        .into_iter()
        .map(|(eigenvalue, multiplicity, basis)| {
            let scaled = c.matrix_scalar_mul(&Matrix::eye(c, a.rows), &eigenvalue, false);
            let equations = c.matrix_sub(&a, &scaled);
            Ok(Eigenspace {
                eigenvalue,
                multiplicity,
                space: Space {
                    basis: basis.into_iter().map(|v| v.data).collect(),
                    equations,
                },
            })
        })
        .collect()
}

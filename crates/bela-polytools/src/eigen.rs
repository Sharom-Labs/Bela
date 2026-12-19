//! `sympy.polys.matrices.eigen`: the eigenvectors of a `DomainMatrix`,
//! over its domain for the rational eigenvalues and over a finite
//! extension by each irreducible factor of the characteristic polynomial
//! for the others; and those as expressions.
//!
//! Ported from SymPy 1.14 (`sympy/polys/matrices/eigen.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polys::finext::FinExtDom;
use bela_polys::matrices::{DMat, Rep};

use crate::Result;
use crate::error::Error;
use crate::expr::Expr;
use crate::poly::{Poly, poly_err};
use crate::roots::RootsOpts;

/// `(field, eigenvalue, multiplicity, basis)` of a rational eigenvalue.
#[derive(Clone, Debug)]
pub struct RationalEigen {
    pub field: Dom,
    pub value: Coef,
    pub mult: usize,
    pub basis: Rep,
}

/// `(field, minpoly, multiplicity, basis)` of the eigenvalues that are the
/// roots of an irreducible `minpoly`, over `FiniteExtension(minpoly)`.
#[derive(Clone, Debug)]
pub struct AlgebraicEigen {
    pub field: Arc<FinExtDom>,
    pub minpoly: Poly,
    pub mult: usize,
    pub basis: Rep,
}

fn dm_err(e: bela_polys::matrices::DMError) -> Error {
    use bela_polys::matrices::DMError;
    let (class, message) = match e {
        DMError::BadInput(m) => ("DMBadInputError", m),
        DMError::Domain(m) => ("DMDomainError", m),
        DMError::NotAField(m) => ("DMNotAField", m),
        DMError::Format(m) => ("DMFormatError", m),
        DMError::NonInvertible(m) => ("DMNonInvertibleMatrixError", m),
        DMError::Rank(m) => ("DMRankError", m),
        DMError::Shape(m) => ("DMShapeError", m),
        DMError::NonSquare(m) => ("DMNonSquareMatrixError", m),
        DMError::Value(m) => ("DMValueError", m),
        DMError::NotImplemented(m) => return Error::NotImplemented(m),
        DMError::PyValue(m) => return Error::InvalidArgument(m),
        DMError::PyType(m) => return Error::Type(m),
        DMError::ZeroDivision(m) => return Error::ZeroDivision(m),
        DMError::Poly(e) => return poly_err(e),
    };
    Error::Polynomial(format!("{class}: {message}"))
}

/// The diagonal matrix of `v`.
fn diag(n: usize, m: usize, v: &Coef, k: &Dom) -> Rep {
    let a = (0..n)
        .map(|i| {
            (0..m)
                .map(|j| if i == j { v.clone() } else { k.zero() })
                .collect()
        })
        .collect();
    Rep::Dense(DMat {
        rows: n,
        cols: m,
        dom: k.clone(),
        a,
    })
}

/// `A - EE` in `A`'s format.
fn minus(a: &Rep, ee: &Rep) -> Result<Rep> {
    let ee = if a.is_dense() {
        ee.clone()
    } else {
        Rep::Sparse(ee.to_sparse())
    };
    a.sub(&ee).map_err(dm_err)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EigenContext {
    /// `dom_eigenvects(A, l)`.
    fn dom_eigenvects(
        &self,
        a: &Rep,
        l: &Expr,
    ) -> Result<(Vec<RationalEigen>, Vec<AlgebraicEigen>)>;
    /// Resolve a generator only if a nonlinear factor actually needs one.
    fn dom_eigenvects_with_generator<E: From<Error>>(
        &self,
        a: &Rep,
        generator: impl FnMut() -> std::result::Result<Expr, E>,
    ) -> std::result::Result<(Vec<RationalEigen>, Vec<AlgebraicEigen>), E>;
    /// `dom_eigenvects_to_sympy(rational, algebraic, Matrix)`: `(eigenvalue,
    /// multiplicity, [vector, ...])` with the vectors' entries.
    #[allow(clippy::type_complexity)]
    fn dom_eigenvects_to_sympy(
        &self,
        rational: &[RationalEigen],
        algebraic: &[AlgebraicEigen],
    ) -> Result<Vec<(Expr, usize, Vec<Vec<Expr>>)>>;
}

impl EigenContext for crate::Context {
    fn dom_eigenvects(
        &self,
        a: &Rep,
        l: &Expr,
    ) -> Result<(Vec<RationalEigen>, Vec<AlgebraicEigen>)> {
        self.dom_eigenvects_with_generator(a, || Ok(l.clone()))
    }
    fn dom_eigenvects_with_generator<E: From<Error>>(
        &self,
        a: &Rep,
        mut generator: impl FnMut() -> std::result::Result<Expr, E>,
    ) -> std::result::Result<(Vec<RationalEigen>, Vec<AlgebraicEigen>), E> {
        let charpoly = a.charpoly().map_err(dm_err)?;
        let (rows, cols) = a.shape();
        let domain = a.dom().clone();
        let (_, factors) =
            bela_polys::factorization::dup_factor_list(&charpoly, &domain).map_err(poly_err)?;
        let (mut rational, mut algebraic) = (vec![], vec![]);
        for (base, exp) in factors {
            if base.len() == 2 {
                let eigenval = domain
                    .quo(&domain.neg(&base[1]), &base[0])
                    .map_err(poly_err)?;
                let ee = diag(rows, cols, &eigenval, &domain);
                let basis = minus(a, &ee)?.nullspace(true).map_err(dm_err)?;
                rational.push(RationalEigen {
                    field: domain.clone(),
                    value: eigenval,
                    mult: exp,
                    basis,
                });
            } else {
                let minpoly = Poly {
                    rep: Dmp::L(base.clone()),
                    gens: vec![generator()?],
                    dom: domain.clone(),
                };
                let field = self.finite_extension(&minpoly)?;
                let k = Dom::FinExt(field.clone());
                let eigenval = field.generator().map_err(poly_err)?;
                let aa = a.convert_to(&k).map_err(dm_err)?;
                let ee = diag(rows, cols, &eigenval, &k);
                let basis = minus(&aa, &ee)?.nullspace(true).map_err(dm_err)?;
                algebraic.push(AlgebraicEigen {
                    field,
                    minpoly,
                    mult: exp,
                    basis,
                });
            }
        }
        Ok((rational, algebraic))
    }
    #[allow(clippy::type_complexity)]
    fn dom_eigenvects_to_sympy(
        &self,
        rational: &[RationalEigen],
        algebraic: &[AlgebraicEigen],
    ) -> Result<Vec<(Expr, usize, Vec<Vec<Expr>>)>> {
        let mut result = vec![];
        for r in rational {
            let value = self.domain_to_sympy(&r.value, &r.field);
            let vects = r
                .basis
                .to_dense()
                .a
                .iter()
                .map(|v| {
                    v.iter()
                        .map(|x| self.domain_to_sympy(x, &r.field))
                        .collect()
                })
                .collect();
            result.push((value, r.mult, vects));
        }
        for a in algebraic {
            let l = a.minpoly.gens[0].clone();
            let k = Dom::FinExt(a.field.clone());
            let vects: Vec<Vec<Expr>> = a
                .basis
                .to_dense()
                .a
                .iter()
                .map(|v| v.iter().map(|x| self.domain_to_sympy(x, &k)).collect())
                .collect();
            let degree = self.poly_degree(&a.minpoly, 0).unwrap_or(0) as usize;
            let minpoly = self.poly_as_expr(&a.minpoly);
            let raw = self.roots_expr(&minpoly, std::slice::from_ref(&l), RootsOpts::default())?;
            let mut eigenvals: Vec<Expr> = match raw {
                Some(raw) => self.roots_merge(raw).into_iter().map(|(r, _)| r).collect(),
                None => vec![],
            };
            if eigenvals.len() != degree {
                eigenvals = (0..degree)
                    .map(|i| {
                        self.crootof_new(
                            crate::rootof::PolyArg::Expr(&minpoly),
                            Some(&l),
                            i as i64,
                            false,
                        )
                    })
                    .collect::<Result<_>>()?;
            }
            for ev in eigenvals {
                let new = vects
                    .iter()
                    .map(|v| {
                        v.iter()
                            .map(|x| self.subs(x, &l, &ev))
                            .collect::<Result<_>>()
                    })
                    .collect::<Result<Vec<_>>>()?;
                result.push((ev, a.mult, new));
            }
        }
        Ok(result)
    }
}

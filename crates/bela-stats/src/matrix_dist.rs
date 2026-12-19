//! Matrix gamma, Wishart, normal and Student T (`stats/matrix_distributions.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::{StatsClass as C, class_of, value_error};
use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};
use crate::matrix_node as immutable;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::shape;
use bela_matrices::expressions::{self as me};
use bela_matrix::Definiteness;
use bela_matrix::prelude::DefiniteContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn parameters(d: &Expr) -> Result<&[Expr]> {
    let names: &[&str] = match class_of(d) {
        Some(C::MatrixGammaDistribution) => &["alpha", "beta", "scale_matrix"],
        Some(C::WishartDistribution) => &["n", "scale_matrix"],
        Some(C::MatrixNormalDistribution) => {
            &["location_matrix", "scale_matrix_1", "scale_matrix_2"]
        }
        Some(C::MatrixStudentTDistribution) => {
            &["nu", "location_matrix", "scale_matrix_1", "scale_matrix_2"]
        }
        _ => {
            return Err(Error::Attribute(
                "not a concrete matrix distribution".into(),
            ));
        }
    };
    let a = d.args();
    if a.len() < names.len() {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            class_of(d).unwrap().name(),
            names[a.len()]
        )));
    }
    Ok(a)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MatrixDistContext {
    /// `dimension` of a matrix distribution.
    fn matrix_dist_dimension(&self, d: &Expr) -> Result<(Expr, Expr)>;
}

impl MatrixDistContext for crate::Context {
    fn matrix_dist_dimension(&self, d: &Expr) -> Result<(Expr, Expr)> {
        let a = parameters(d)?;
        let matrix = match class_of(d) {
            Some(C::MatrixGammaDistribution) => &a[2],
            Some(C::WishartDistribution | C::MatrixStudentTDistribution) => &a[1],
            Some(C::MatrixNormalDistribution) => &a[0],
            _ => return Err(Error::Attribute("dimension".into())),
        };
        shape(matrix)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MatrixDistContextInternal {
    fn matrix_dist_set(&self, d: &Expr) -> Result<Expr>;
    fn matrix_scale_check(&self, matrix: &Expr, square_error: &str) -> Result<()>;
    fn matrix_dist_check(&self, d: &Expr) -> Result<()>;
    /// The unevaluated matrix-expression density (no eager inverse/trace/det).
    fn matrix_dist_pdf(&self, d: &Expr, x: &Expr) -> Result<Expr>;
}

impl MatrixDistContextInternal for crate::Context {
    fn matrix_dist_set(&self, d: &Expr) -> Result<Expr> {
        let (n, m) = self.matrix_dist_dimension(d)?;
        self.matrix_set(&n, &m, &self.reals())
    }
    fn matrix_scale_check(&self, matrix: &Expr, square_error: &str) -> Result<()> {
        let symbol = me::is(matrix, MatClass::MatrixSymbol)
            || class_of(matrix) == Some(C::RandomMatrixSymbol);
        if !symbol {
            if !me::is_explicit(matrix) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'is_positive_definite'",
                    crate::order::class_name(matrix)
                )));
            }
            let m = immutable::to_matrix(matrix)?;
            if self.matrix_definiteness(&m, Definiteness::PositiveDefinite)? == Some(false) {
                return Err(value_error("The shape matrix must be positive definite."));
            }
        }
        if me::is_square(matrix)? == Some(false) {
            return Err(value_error(square_error));
        }
        Ok(())
    }
    fn matrix_dist_check(&self, d: &Expr) -> Result<()> {
        let a = parameters(d)?;
        let positive = |e: &Expr, message: &str| -> Result<()> {
            if ask(e, Fact::Positive) == Some(false) {
                return Err(value_error(message));
            }
            Ok(())
        };
        match class_of(d) {
            Some(C::MatrixGammaDistribution | C::WishartDistribution) => {
                self.matrix_scale_check(a.last().unwrap(), "Should be square matrix")?;
                positive(&a[0], "Shape parameter should be positive.")?;
                if class_of(d) == Some(C::MatrixGammaDistribution) {
                    positive(&a[1], "Scale parameter should be positive.")?;
                }
            }
            Some(C::MatrixNormalDistribution | C::MatrixStudentTDistribution) => {
                let student = class_of(d) == Some(C::MatrixStudentTDistribution);
                let offset = usize::from(student);
                let (n, p) = shape(&a[offset])?;
                let (u, v) = (&a[offset + 1], &a[offset + 2]);
                // SymPy validates both positive-definiteness predicates before
                // testing either square shape.
                for m in [u, v] {
                    let symbol = me::is(m, MatClass::MatrixSymbol)
                        || class_of(m) == Some(C::RandomMatrixSymbol);
                    if !symbol {
                        if !me::is_explicit(m) {
                            return Err(Error::Attribute(format!(
                                "'{}' object has no attribute 'is_positive_definite'",
                                crate::order::class_name(m)
                            )));
                        }
                        if self.matrix_definiteness(
                            &immutable::to_matrix(m)?,
                            Definiteness::PositiveDefinite,
                        )? == Some(false)
                        {
                            return Err(value_error("The shape matrix must be positive definite."));
                        }
                    }
                }
                if me::is_square(u)? == Some(false) {
                    return Err(value_error("Scale matrix 1 should be be square matrix"));
                }
                if me::is_square(v)? == Some(false) {
                    return Err(value_error("Scale matrix 2 should be be square matrix"));
                }
                let (first, second) = if student { (&p, &n) } else { (&n, &p) };
                if shape(u)?.0 != *first {
                    return Err(value_error(format!(
                        "Scale matrix 1 should be of shape {first} x {first}"
                    )));
                }
                if shape(v)?.0 != *second {
                    return Err(value_error(format!(
                        "Scale matrix 2 should be of shape {second} x {second}"
                    )));
                }
                if student {
                    positive(&a[0], "Degrees of freedom must be positive")?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn matrix_dist_pdf(&self, d: &Expr, x: &Expr) -> Result<Expr> {
        if !me::is_explicit(x)
            && !me::is(x, MatClass::MatrixSymbol)
            && class_of(x) != Some(C::RandomMatrixSymbol)
        {
            return Err(value_error(format!(
                "{x} should be an isinstance of Matrix or MatrixSymbol"
            )));
        }
        let a = parameters(d)?;
        let inv = |m: &Expr| me::matpow::inverse(self, m, None);
        // The source uses Python matrix operators, whose eager .doit() differs
        // from Context's scalar constructor/postprocessor arithmetic.
        let product = |factors: Vec<Expr>| -> Result<Expr> {
            let mut factors = factors.into_iter();
            let first = factors.next().expect("nonempty matrix product");
            factors.try_fold(first, |a, b| me::ops::mul(&a, &b))
        };
        let subtract = |x: &Expr, y: &Expr| -> Result<Expr> {
            me::ops::binary(me::ops::Op::Sub, x, y)?
                .ok_or_else(|| Error::Type("invalid matrix subtraction".into()))
        };
        let det = |m: &Expr| me::determinant::new(self, m);
        let tr = |m: &Expr| me::trace::new(self, m);
        let transpose = |m: &Expr| me::transpose::transpose(self, m);
        let half = |e: &Expr| self.div(e, &self.int(2));
        let mg = |alpha: Expr, p: Expr| self.func(Func::Multigamma, &[alpha, p]);
        match class_of(d) {
            Some(C::MatrixGammaDistribution | C::WishartDistribution) => {
                let gamma = class_of(d) == Some(C::MatrixGammaDistribution);
                let scale = a.last().unwrap();
                let p = shape(scale)?.0;
                let alpha = if gamma { a[0].clone() } else { half(&a[0])? };
                let beta = if gamma { a[1].clone() } else { self.int(2) };
                let negative = me::ops::neg(&inv(scale)?)?;
                let sigma = me::ops::binary(me::ops::Op::Div, &me::ops::mul(&negative, x)?, &beta)?
                    .ok_or_else(|| Error::Type("invalid matrix division".into()))?;
                let num = self.func(Func::Exp, &[tr(&sigma)?])?;
                let denom = self.mul([
                    self.pow(&beta, &self.mul([p.clone(), alpha.clone()])?)?,
                    mg(alpha.clone(), p.clone())?,
                ])?;
                let exponent = if gamma {
                    self.sub(&alpha, &half(&self.add([p, self.one()])?)?)?
                } else {
                    half(&self.sub(&self.sub(&a[0], &p)?, &self.one())?)?
                };
                self.mul([
                    self.div(&num, &denom)?,
                    self.pow(&det(scale)?, &self.neg(&alpha)?)?,
                    self.pow(&det(x)?, &exponent)?,
                ])
            }
            Some(C::MatrixNormalDistribution) => {
                let (m, u, v) = (&a[0], &a[1], &a[2]);
                let (n, p) = shape(m)?;
                let delta = subtract(x, m)?;
                let product = product(vec![inv(v)?, transpose(&delta), inv(u)?, delta])?;
                let num = self.func(Func::Exp, &[self.neg(&half(&tr(&product)?)?)?])?;
                let den = self.mul([
                    self.pow(
                        &self.mul([self.int(2), self.pi()])?,
                        &half(&self.mul([n.clone(), p.clone()])?)?,
                    )?,
                    self.pow(&det(u)?, &half(&p)?)?,
                    self.pow(&det(v)?, &half(&n)?)?,
                ])?;
                self.div(&num, &den)
            }
            Some(C::MatrixStudentTDistribution) => {
                let (nu, m, omega, sigma) = (&a[0], &a[1], &a[2], &a[3]);
                let (n, p) = shape(m)?;
                let upper =
                    half(&self.sub(&self.add([nu.clone(), n.clone(), p.clone()])?, &self.one())?)?;
                let lower = half(&self.sub(&self.add([nu.clone(), p.clone()])?, &self.one())?)?;
                // Explicit Matrix.shape is a pair of Python ints: n/2 in
                // these three source powers is a float, unlike S(n)/2 or
                // MatrixSymbol.shape. Keep that observable distinction.
                let shape_half = |v: &Expr| -> Result<Expr> {
                    if me::is_explicit(m) {
                        Ok(self.float(self.int_of(v)? as f64 / 2.0))
                    } else {
                        half(v)
                    }
                };
                let numerator = self.mul([
                    mg(upper.clone(), p.clone())?,
                    self.pow(&det(omega)?, &self.neg(&shape_half(&n)?)?)?,
                    self.pow(&det(sigma)?, &self.neg(&shape_half(&p)?)?)?,
                ])?;
                let denominator = self.mul([
                    self.pow(&self.pi(), &shape_half(&self.mul([n.clone(), p.clone()])?)?)?,
                    mg(lower, p)?,
                ])?;
                let delta = subtract(x, m)?;
                let product = product(vec![
                    inv(sigma)?,
                    delta.clone(),
                    inv(omega)?,
                    transpose(&delta),
                ])?;
                // eye(n), an explicit identity, is intentional in SymPy's pdf.
                let nn = usize::try_from(self.int_of(&n)?).map_err(|_| {
                    value_error(format!(
                        "Cannot create a {n} x {n} matrix. Both dimensions must be positive"
                    ))
                })?;
                let eye = immutable::from_matrix(self, &crate::matrix_data::Matrix::eye(self, nn));
                let inside = me::ops::binary(me::ops::Op::Add, &eye, &product)?
                    .ok_or_else(|| Error::Type("invalid matrix addition".into()))?;
                self.mul([
                    self.div(&numerator, &denominator)?,
                    self.pow(&det(&inside)?, &self.neg(&upper)?)?,
                ])
            }
            _ => Err(Error::Attribute("pdf".into())),
        }
    }
}

//! ContinuousMarkovChain.transition_probabilities: diagonalize first,
//! otherwise use the matrix exponential's Jordan algorithm.
use crate::Result;
use crate::expr::{Expr, Func};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrices::expressions as me;
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::EigenMpmathContext as _;
use bela_matrix::prelude::FunctionsContext as _;
use bela_matrix::prelude::JordanContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyGcdContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovTransitionContext {
    fn markov_transition(&self, generator: Option<&Expr>) -> Result<Option<Expr>>;
}

impl MarkovTransitionContext for crate::Context {
    fn markov_transition(&self, generator: Option<&Expr>) -> Result<Option<Expr>> {
        let Some(generator) = generator else {
            return Ok(None);
        };
        let t = self.dummy(Some("t"), &[], None)?;
        let body = if me::is_explicit(generator) {
            let m = immutable::to_matrix(generator)?;
            let dense = me::is(generator, me::MatClass::ImmutableDenseMatrix);
            let floating = self.matrix_eig_by_mpmath_pub(&m);
            let eigen = if !dense {
                vec![]
            } else if floating {
                self.matrix_eigenvects_mpmath(&m)?
            } else {
                self.matrix_eigenvects(&m)?
            };
            if dense && eigen.iter().all(|(_, mult, basis)| *mult == basis.len()) {
                let mut columns = vec![];
                let mut diagonal = vec![];
                for (value, mult, basis) in eigen {
                    diagonal.extend((0..mult).map(|_| value.clone()));
                    for mut v in basis {
                        if !floating {
                            let gcd = if let Some(g) = self.numeric_gcd_list(&v.data, true)? {
                                g
                            } else {
                                let mut g = self.zero();
                                for x in &v.data {
                                    g = self.poly_gcd(&g, x, &[])?;
                                }
                                g
                            };
                            for x in &mut v.data {
                                *x = self.simplify(&self.div(x, &gcd)?, Default::default())?;
                            }
                        }
                        columns.push(v);
                    }
                }
                let q = Matrix::new(
                    m.rows,
                    m.cols,
                    (0..m.rows)
                        .flat_map(|i| columns.iter().map(move |v| v.get(i, 0).clone()))
                        .collect(),
                );
                let mut d = Matrix::zeros(self, m.rows, m.cols);
                for (i, value) in diagonal.iter().enumerate() {
                    d.set(i, i, value.clone());
                }
                // Preserve exp(t*D)'s own Jordan/block simplification, rather
                // than replacing it by scalar exp(t*lambda) by hand.
                let exponential = self.matrix_exp(&self.matrix_scalar_mul(&d, &t, true))?;
                let result =
                    self.matrix_mul(&self.matrix_mul(&q, &exponential), &self.matrix_inv(&q)?);
                immutable::from_matrix(self, &result)
            } else {
                immutable::from_matrix_like(
                    generator,
                    &self.matrix_exp(&self.matrix_scalar_mul(&m, &t, true))?,
                )
            }
        } else {
            let product = if me::is_matrix(generator) {
                me::ops::mul(&t, generator)?
            } else {
                self.mul([t.clone(), generator.clone()])?
            };
            self.func(Func::Exp, &[product])?
        };
        Ok(Some(self.lambda1(&t, &body)?))
    }
}

//! `sympy.polys.multivariate_resultants`: the Dixon ([`dixon`]) and
//! Macaulay ([`macaulay`]) formulations of the resultant of several
//! multivariate polynomials, as matrices of their coefficients.
//!
//! Ported from SymPy 1.14 (`sympy/polys/multivariate_resultants.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod dixon;
pub mod macaulay;

use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;

/// A `ValueError` of these classes.
pub(crate) fn value_error(m: &str) -> Error {
    Error::InvalidArgument(m.into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MultivariateResultantsContextInternal {
    /// `Poly(f, *gens)` (generators found when `gens` is empty).
    fn mr_poly(&self, f: &Expr, gens: &[Expr]) -> Result<Poly>;
    /// `degree_list(f, *gens)`: the degree in each generator (`None` for
    /// the zero polynomial's `-oo`).
    fn mr_degree_list(&self, f: &Poly) -> Vec<Option<i64>>;
    /// `Poly(f, *gens).coeff_monomial(m)` for the exponents `m`.
    fn mr_coeff_monomial(&self, f: &Poly, m: &[usize]) -> Expr;
    /// The monomial `prod(gens[i]**m[i])`.
    fn mr_monomial(&self, gens: &[Expr], m: &[usize]) -> Expr;
}

impl MultivariateResultantsContextInternal for crate::Context {
    fn mr_poly(&self, f: &Expr, gens: &[Expr]) -> Result<Poly> {
        let opts = PolyOpts {
            gens: gens.to_vec(),
            ..PolyOpts::default()
        };
        self.poly_new_opts(f, &opts)
    }
    fn mr_degree_list(&self, f: &Poly) -> Vec<Option<i64>> {
        (0..f.gens.len()).map(|i| self.poly_degree(f, i)).collect()
    }
    fn mr_coeff_monomial(&self, f: &Poly, m: &[usize]) -> Expr {
        self.poly_as_dict(f)
            .into_iter()
            .find(|(k, _)| k.as_slice() == m)
            .map(|(_, c)| c)
            .unwrap_or_else(|| self.zero())
    }
    fn mr_monomial(&self, gens: &[Expr], m: &[usize]) -> Expr {
        let factors = gens
            .iter()
            .zip(m)
            .filter(|(_, e)| **e > 0)
            .map(|(g, e)| self.pow_(g, &self.int(*e as i64)))
            .collect();
        self.mul_(factors)
    }
}

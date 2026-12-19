//! Root-preserving conditioning of real numerical polynomials.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use bela_polys::densearith::{dmp_exquo_ground, dmp_max_norm};
use bela_polys::densebasic::{Dmp, dmp_try_convert};
use bela_polys::domain::{Coef, Dom, PolyError};

use super::{Poly, poly_err};
use crate::Result;

#[cfg(test)]
#[path = "numeric_factors/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyNumericFactorsContext {
    /// Factor a univariate RR polynomial using its exact binary coefficients,
    /// then scale each factor to unit max norm and restore the original RR
    /// precision. Units are omitted: callers use only the roots.
    ///
    /// Ordinary RR factorization limits rational denominators. That is useful
    /// for approximate factorization but can merge close, distinct roots.
    fn poly_numeric_real_factors(&self, p: &Poly) -> Result<Vec<(Poly, usize)>>;
}

impl PolyNumericFactorsContext for crate::Context {
    fn poly_numeric_real_factors(&self, p: &Poly) -> Result<Vec<(Poly, usize)>> {
        if p.gens.len() != 1 || !matches!(p.dom, Dom::RR(_)) {
            return Err(poly_err(PolyError::Domain(
                "numeric real factors require a univariate RR polynomial".into(),
            )));
        }
        let coefficients = p
            .rep
            .leaf()
            .iter()
            .map(|coefficient| {
                let Coef::Real(value, _) = coefficient else {
                    return Err(poly_err(PolyError::Domain(
                        "expected RR coefficient".into(),
                    )));
                };
                let (n, d) = bela_polys::floats::to_rational(value, &BigInt::from(1), false)
                    .map_err(poly_err)?;
                Ok(Coef::Rat(BigRational::new(n, d)))
            })
            .collect::<Result<Vec<_>>>()?;
        let exact = Poly {
            rep: Dmp::L(coefficients),
            gens: p.gens.clone(),
            dom: Dom::QQ,
        };
        self.poly_factor_list(&exact)?
            .1
            .into_iter()
            .map(|(mut factor, multiplicity)| {
                let norm = dmp_max_norm(&factor.rep, 0, &factor.dom);
                factor.rep =
                    dmp_exquo_ground(&factor.rep, &norm, 0, &factor.dom).map_err(poly_err)?;
                let rep = dmp_try_convert(&factor.rep, 0, &factor.dom, &p.dom).map_err(poly_err)?;
                Ok((self.poly_per(p, rep), multiplicity))
            })
            .collect()
    }
}

//! Capabilities required by polynomial algorithms, not domain inference.
//!
//! EX can store a numerical complex value whose real/imaginary component is
//! infinite. That storage permission is not a finite complex coefficient
//! certificate. In particular it must not bypass the numerical validation
//! that polynomial integration and partial fractions used before #30765.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::poly::{Poly, dom_coef_to_expr, expr_gen, expr_to_coef};
use bela_polys::domain::Dom;

thread_local! {
    static VALIDATING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run only the historical coefficient-domain validation; a successful
/// computed value is deliberately discarded and can never be a primitive.
pub fn validate_coefficient_algorithm<T, E>(
    algorithm: impl FnOnce() -> std::result::Result<T, E>,
) -> std::result::Result<(), E> {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            VALIDATING.set(self.0);
        }
    }
    let _restore = Restore(VALIDATING.replace(true));
    algorithm().map(|_| ())
}

pub fn coefficient_validation_active() -> bool {
    VALIDATING.get()
}

pub fn needs_coefficient_validation(e: &crate::Expr) -> bool {
    use crate::expr::{Node, Special};
    !VALIDATING.get()
        && crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|e| {
                matches!(
                    e.node(),
                    Node::Special(
                        Special::Infinity
                            | Special::NegativeInfinity
                            | Special::ComplexInfinity
                            | Special::NaN
                    )
                ) || matches!(e.node(), Node::Pow([base, _]) if base.is_zero())
                // A zero base has a nonfinite logarithmic coefficient in the
                // exponential differential tower, even before rewriting it.
            })
}

#[cfg(test)]
#[path = "coefficient_domain/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CoefficientDomainContext {
    /// Validate numerical complex ground coefficients at a caller that needs
    /// finite complex polynomial arithmetic. Leave symbolic coefficients and
    /// the inferred domain untouched. Conversion is the existing explicit CC
    /// conversion (including its real/imaginary validation), not an exception
    /// translation or a second, pre-adoption domain inference policy.
    fn require_finite_complex_ground(&self, p: &Poly) -> Result<()>;
    /// Preserve the coefficient representation used by the legacy validation
    /// stages of rational algorithms. This is *explicit formal storage*, not
    /// a claim that a nonfinite expression is a field element. Never use it
    /// to specialize a newly computed primitive. Ordinary domain inference
    /// still returns EX; opaque/dependent coefficients remain EX here too.
    fn formal_coefficient_validation(
        &self,
        polys: &[Poly],
        field: bool,
    ) -> Result<Option<Vec<Poly>>>;
}

impl CoefficientDomainContext for crate::Context {
    fn require_finite_complex_ground(&self, p: &Poly) -> Result<()> {
        if !p.dom.is_ex() {
            return Ok(());
        }
        for (_, coefficient) in self.poly_terms(p) {
            if self.pure_complex(&coefficient).is_some() {
                expr_to_coef(&coefficient, &Dom::CC(53))?;
            }
        }
        Ok(())
    }
    fn formal_coefficient_validation(
        &self,
        polys: &[Poly],
        field: bool,
    ) -> Result<Option<Vec<Poly>>> {
        if !VALIDATING.get() {
            return Ok(None);
        }
        self.formal_rational_coefficients(polys, field)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CoefficientDomainContextInternal {
    /// Explicit coefficient storage for rational identities, after the
    /// caller's historical coefficient validation has succeeded. This is not
    /// automatic inference or a finite-complex arithmetic certificate, and
    /// is deliberately restricted to polynomial algorithms. Integration must
    /// continue to use the validation-only entry point above.
    fn formal_rational_coefficients(
        &self,
        polys: &[Poly],
        field: bool,
    ) -> Result<Option<Vec<Poly>>>;
}

impl CoefficientDomainContextInternal for crate::Context {
    fn formal_rational_coefficients(
        &self,
        polys: &[Poly],
        field: bool,
    ) -> Result<Option<Vec<Poly>>> {
        use crate::expr::{Node, Special};
        use crate::hash::ExprSet;
        use bela_polys::rings::PolyRing;

        if !polys.iter().any(|p| p.dom.is_ex()) {
            return Ok(None);
        }
        let coefficients: Vec<_> = polys
            .iter()
            .flat_map(|p| self.poly_terms(p).into_iter().map(|(_, c)| c))
            .collect();
        let mut parts: Vec<_> = coefficients
            .iter()
            .map(|c| self.as_numer_denom(c).0)
            .collect();
        parts.extend(coefficients.iter().map(|c| self.as_numer_denom(c).1));
        let parts = parts.iter().map(|c| self.expand_(c)).collect::<Vec<_>>();
        let (terms, generators) = self.parallel_dict_no_gens(&parts);
        if !generators.iter().any(|g| {
            matches!(
                g.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        }) {
            return Ok(None);
        }
        // As in the original coefficient representation, sharing a symbol
        // prevents certification as independent coefficient indeterminates.
        let mut symbols = ExprSet::default();
        for generator in &generators {
            if crate::assume::is_number(generator)
                && crate::assume::facts(generator).algebraic() == Some(true)
            {
                return Ok(None);
            }
            let free = self.free_symbols(generator);
            if free.iter().any(|s| symbols.contains(s)) {
                return Ok(None);
            }
            symbols.extend(free);
        }
        let (numerators, denominators) = terms.split_at(coefficients.len());
        let fractions = field
            || denominators
                .iter()
                .any(|p| p.len() != 1 || p[0].0.iter().any(|power| !power.is_zero()));
        let ground_coefficients: Vec<_> = if fractions {
            terms
                .iter()
                .flat_map(|p| p.iter().map(|(_, c)| c.clone()))
                .collect()
        } else {
            numerators
                .iter()
                .zip(denominators)
                .flat_map(|(n, d)| n.iter().map(|(_, c)| self.div_(c, &d[0].1)))
                .collect()
        };
        let (ground, _) = self.construct_domain(&ground_coefficients)?;
        if !ground.is_numerical() {
            return Ok(None);
        }
        let ring = PolyRing::new(generators.iter().map(expr_gen).collect(), ground);
        let domain = if fractions {
            Dom::Frac(ring)
        } else {
            Dom::Poly(ring)
        };
        // Construction (as opposed to Domain.convert) builds the formal
        // generators directly. Later Domain.convert still rejects nonfinite
        // atoms normally: that distinction is part of the actual validation.
        use bela_polys::densebasic::{dmp_from_dict, dmp_to_dict};
        polys
            .iter()
            .map(|p| {
                let level = p.gens.len() - 1;
                let terms = dmp_to_dict(&p.rep, level)
                    .into_iter()
                    .map(|(m, a)| {
                        let expression = dom_coef_to_expr(self, &a, &p.dom);
                        self.sympy_to_coef(&expression, &domain).map(|a| (m, a))
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(Poly {
                    rep: dmp_from_dict(&terms, level, &domain),
                    gens: p.gens.clone(),
                    dom: domain.clone(),
                })
            })
            .collect::<Result<Vec<_>>>()
            .map(Some)
    }
}

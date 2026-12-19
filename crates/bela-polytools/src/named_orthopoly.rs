//! Polynomial generation behind the kernel orthogonal-function eval rules.
use super::poly::{Poly, poly_err};
use crate::error::Error;
use crate::expr::Compound;
use crate::orthopoly_data::OrthoKind;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Result};
use num_traits::{Signed as _, ToPrimitive as _};
use bela_polys::densebasic::{Dmp, dup_strip};
use bela_polys::domain::Dom;
use bela_polys::orthopolys as op;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NamedOrthopolyContext {
    fn named_poly(
        &self,
        kind: OrthoKind,
        n: &Expr,
        x: Option<&Expr>,
        params: &[Expr],
    ) -> Result<Poly>;
}

impl NamedOrthopolyContext for crate::Context {
    fn named_poly(
        &self,
        kind: OrthoKind,
        n: &Expr,
        x: Option<&Expr>,
        params: &[Expr],
    ) -> Result<Poly> {
        self.check(n)?;
        self.check_all(params)?;
        if params.len() != kind.params() {
            return Err(Error::Type(format!(
                "{} takes {} parameter(s), got {}",
                kind.title(),
                kind.params(),
                params.len()
            )));
        }
        // `if n < 0: raise ValueError(...)`; `spherical_bessel_fn` takes
        // `abs(n)` instead.
        let negative = self.relational_truth(Compound::StrictLessThan, n, &self.zero())?;
        if negative && kind != OrthoKind::SphericalBesselFn {
            return Err(Error::InvalidArgument(format!(
                "Cannot generate {} of index {}",
                kind.title(),
                crate::display::to_str(n)
            )));
        }
        let head = match x {
            Some(x) => {
                self.check(x)?;
                x.clone()
            }
            None => self.dummy(Some("x"), &[], None)?,
        };
        let m = self.o_int(n)?;
        let deg = m
            .abs()
            .to_usize()
            .ok_or_else(|| Error::Unsupported("an orthogonal polynomial of huge degree".into()))?;
        let (dom, tail) = match kind {
            OrthoKind::Jacobi | OrthoKind::Gegenbauer | OrthoKind::Laguerre => {
                self.construct_domain_opt(params, true, None)?
            }
            OrthoKind::Legendre
            | OrthoKind::Bernoulli
            | OrthoKind::BernoulliC
            | OrthoKind::Euler => (Dom::QQ, vec![]),
            _ => (Dom::ZZ, vec![]),
        };
        let rep = match kind {
            OrthoKind::Jacobi => op::dup_jacobi(deg, &tail[0], &tail[1], &dom),
            OrthoKind::Gegenbauer => op::dup_gegenbauer(deg, &tail[0], &dom),
            OrthoKind::Laguerre => op::dup_laguerre(deg, &tail[0], &dom),
            OrthoKind::Legendre => op::dup_legendre(deg, &dom),
            OrthoKind::ChebyshevT => Ok(op::dup_chebyshevt(deg, &dom)),
            OrthoKind::ChebyshevU => Ok(op::dup_chebyshevu(deg, &dom)),
            OrthoKind::Hermite => Ok(op::dup_hermite(deg, &dom)),
            OrthoKind::HermiteProb => Ok(op::dup_hermite_prob(deg, &dom)),
            OrthoKind::Bernoulli => bela_polys::appellseqs::dup_bernoulli(deg, &dom),
            OrthoKind::BernoulliC => bela_polys::appellseqs::dup_bernoulli_c(deg, &dom),
            OrthoKind::Genocchi => bela_polys::appellseqs::dup_genocchi(deg, &dom),
            OrthoKind::Euler => bela_polys::appellseqs::dup_euler(deg, &dom),
            OrthoKind::Andre => bela_polys::appellseqs::dup_andre(deg, &dom),
            OrthoKind::SphericalBesselFn => Ok(if negative {
                op::dup_spherical_bessel_fn_minus(deg, &dom)
            } else {
                op::dup_spherical_bessel_fn(deg, &dom)
            }),
        }
        .map_err(|e| match e {
            // `PythonMPQ`'s integer `//` (worded per Python by the binding).
            bela_polys::domain::PolyError::ZeroDivision => {
                Error::ZeroDivision("integer division or modulo by zero".into())
            }
            e => poly_err(e),
        })?;
        // `spherical_bessel_fn`'s generator is `QQ(1)/x`.
        let head = if kind == OrthoKind::SphericalBesselFn {
            self.div_(&self.one(), &head)
        } else {
            head
        };
        Ok(Poly {
            rep: Dmp::L(dup_strip(rep)),
            gens: vec![head],
            dom,
        })
    }
}

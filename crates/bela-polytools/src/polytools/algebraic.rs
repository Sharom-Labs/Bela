//! `Poly`'s methods for algebraic coefficients: `lift`, `norm` and
//! `sqf_norm`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::{Dom, PolyError};
use bela_polys::factorization as af;

use crate::Result;
use crate::poly::{Poly, poly_err};

fn algebraic(f: &Poly) -> Result<&std::sync::Arc<bela_polys::anp::AlgDom>> {
    match &f.dom {
        Dom::Alg(a) => Ok(a),
        _ => Err(poly_err(PolyError::Domain(
            "ground domain must be algebraic".into(),
        ))),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsAlgebraicContext {
    /// `Poly.lift()`: the algebraic coefficients made rational.
    fn poly_lift(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.norm()`: the product of the conjugates, over `QQ`.
    fn poly_norm(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.sqf_norm()`: `(s, f(x - s*a), norm)` with a square-free norm.
    fn poly_sqf_norm(&self, f: &Poly) -> Result<(Vec<i64>, Poly, Poly)>;
}

impl PolytoolsAlgebraicContext for crate::Context {
    fn poly_lift(&self, f: &Poly) -> Result<Poly> {
        let u = f.gens.len() - 1;
        let rep = af::dmp_lift(&f.rep, u, &f.dom).map_err(poly_err)?;
        let dom = if f.dom == Dom::ZZ_I { Dom::ZZ } else { Dom::QQ };
        Ok(Poly {
            rep,
            gens: f.gens.clone(),
            dom,
        })
    }
    fn poly_norm(&self, f: &Poly) -> Result<Poly> {
        let u = f.gens.len() - 1;
        let rep = af::dmp_norm(&f.rep, u, algebraic(f)?).map_err(poly_err)?;
        Ok(Poly {
            rep,
            gens: f.gens.clone(),
            dom: Dom::QQ,
        })
    }
    fn poly_sqf_norm(&self, f: &Poly) -> Result<(Vec<i64>, Poly, Poly)> {
        let u = f.gens.len() - 1;
        let (s, g, r) = af::dmp_sqf_norm(&f.rep, u, algebraic(f)?).map_err(poly_err)?;
        let per = |rep, dom| Poly {
            rep,
            gens: f.gens.clone(),
            dom,
        };
        Ok((s, per(g, f.dom.clone()), per(r, Dom::QQ)))
    }
}

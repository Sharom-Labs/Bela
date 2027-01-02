//! Greatest common divisors over the Gaussian numbers of polynomials without an
//! imaginary part. The one over the integers or the rational numbers is also one
//! over the Gaussian numbers, and much faster to find.

use std::sync::Arc;

use super::{PolyRing, SPoly};
use crate::domain::{Coef, Dom, PResult};

/// `p` in `ring`, the same one over the real domain, if it has no imaginary part.
fn real(p: &SPoly, ring: &Arc<PolyRing>) -> Option<SPoly> {
    let terms = p.terms.iter().map(|(m, c)| {
        let c = match c {
            Coef::GInt(z) if z.1 == 0.into() => Coef::Int(z.0.clone()),
            Coef::GRat(z) if *z.1.numer() == 0.into() => Coef::Rat(z.0.clone()),
            _ => return None,
        };
        Some((m.clone(), c))
    });
    Some(SPoly::from_terms(ring, terms.collect::<Option<Vec<_>>>()?))
}

/// The divisor with a positive leading coefficient, or 1 over a field, and the
/// two cofactors.
pub(super) fn gcd(f: &SPoly, g: &SPoly) -> Option<PResult<(SPoly, SPoly, SPoly)>> {
    let domain = match f.k() {
        Dom::ZZ_I => Dom::ZZ,
        Dom::QQ_I => Dom::QQ,
        _ => return None,
    };
    let ring = PolyRing::with_order(f.ring.symbols.clone(), domain, f.ring.order);
    let (a, b) = (real(f, &ring)?, real(g, &ring)?);
    Some(a.gcd_raw(&b).and_then(|(h, a, b)| {
        let negative = ring.dom.is_negative(&h.lc());
        let back = |p: SPoly| if negative { p.neg() } else { p }.set_ring(&f.ring);
        Ok((back(h)?, back(a)?, back(b)?))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rings::{Gen, NamedGen};
    use proptest::prelude::*;

    fn raw() -> impl Strategy<Value = Vec<([usize; 3], i64)>> {
        prop::collection::vec(([0usize..3, 0usize..3, 0usize..3], -4i64..5), 1..5)
    }

    proptest! {
        #[test]
        fn a_real_gcd_is_the_gaussian_one(a in raw(), b in raw(), common in raw(), field: bool) {
            let domain = if field { Dom::QQ_I } else { Dom::ZZ_I };
            let names = ["x", "y", "z"].map(|n| Gen(Arc::new(NamedGen(n.into()))));
            let ring = PolyRing::new(names.to_vec(), domain);
            let poly = |raw: &[([usize; 3], i64)]| {
                raw.iter().fold(SPoly::zero(&ring), |p, (m, c)| {
                    let c = ring.dom.from_int(*c);
                    p.add(&SPoly::from_terms(&ring, [(m.to_vec(), c)]))
                })
            };
            let common = poly(&common);
            let (f, g) = (poly(&a).mul(&common), poly(&b).mul(&common));
            prop_assume!(!f.is_zero() && !g.is_zero());
            let found = gcd(&f, &g).unwrap().unwrap();
            prop_assert_eq!(&found.0.mul(&found.1), &f);
            prop_assert_eq!(&found.0.mul(&found.2), &g);
            prop_assert_eq!(found, f.gcd_dense(&g).unwrap());
        }
    }
}

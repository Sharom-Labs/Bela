use super::coprime;
use crate::domain::{Coef, Dom};
use crate::rings::{Gen, NamedGen, PolyRing, SPoly};
use num_bigint::BigInt;
use proptest::prelude::*;
use std::sync::Arc;

type Raw = Vec<([usize; 3], i64)>;

fn poly(ring: &Arc<PolyRing>, raw: &Raw) -> SPoly {
    let mut p = SPoly::zero(ring);
    for (m, c) in raw {
        p = p.add(&SPoly::from_terms(
            ring,
            vec![(m.to_vec(), Coef::Int(BigInt::from(*c)))],
        ));
    }
    p
}

fn raw() -> impl Strategy<Value = Raw> {
    prop::collection::vec(([0usize..3, 0usize..3, 0usize..3], -4i64..5), 1..5)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    /// The certificate never claims coprimality for polynomials whose gcd
    /// (by the heuristic gcd) has positive degree, including products with
    /// a forced common factor.
    #[test]
    fn coprime_certificate_agrees_with_gcd(a in raw(), b in raw(), common in raw(), share in any::<bool>()) {
        let names = ["x", "y", "z"].map(|n| Gen(Arc::new(NamedGen(n.into()))));
        let ring = PolyRing::new(names.to_vec(), Dom::ZZ);
        let (mut f, mut g) = (poly(&ring, &a), poly(&ring, &b));
        if share {
            let h = poly(&ring, &common);
            f = f.mul(&h);
            g = g.mul(&h);
        }
        prop_assume!(!f.is_zero() && !g.is_zero());
        let bound = super::super::line_gcd::bound(&f, &g);
        if share {
            let h = poly(&ring, &common);
            if let Some(bound) = bound {
                prop_assert!(bound >= super::super::line_gcd::degree(&h).unwrap());
            }
        }
        if coprime(&f, &g)
            && let Ok((h, _, _)) = super::super::heugcd_heuristic(&f, &g)
        {
            prop_assert!(h.is_ground());
        }
    }
}

#[test]
fn coprime_certificate_proves_generic_pairs() {
    let names = ["x", "y", "z"].map(|n| Gen(Arc::new(NamedGen(n.into()))));
    let ring = PolyRing::new(names.to_vec(), Dom::ZZ);
    // x*y + z + 1 and x**2 - y*z: coprime, so the gcd is the integer content
    let f = poly(&ring, &vec![([1, 1, 0], 2), ([0, 0, 1], 2), ([0, 0, 0], 2)]);
    let g = poly(&ring, &vec![([2, 0, 0], 4), ([0, 1, 1], -4)]);
    assert!(coprime(&f, &g));
    let (h, cff, cfg) = super::super::heugcd(&f, &g).unwrap();
    assert_eq!(h, SPoly::ground(&ring, Coef::Int(BigInt::from(2))));
    assert_eq!((cff.mul(&h), cfg.mul(&h)), (f.clone(), g.clone()));
    assert!(!coprime(&f.mul(&g), &g));
}

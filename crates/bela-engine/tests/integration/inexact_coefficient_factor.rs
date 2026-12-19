//! Exact dyadic reconstruction and domain ownership at the factor boundary.
use std::sync::Arc;

use bela_polys::densearith::{dmp_mul, dmp_mul_ground, dmp_pow};
use bela_polys::densebasic::{dmp_ground, dmp_to_dict};
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{Gen, PolyRing, SPoly};
use bela_polys_factor::factortools::dmp_factor_list;

fn check_coefficient(a: &Coef, k: &Dom) {
    match (a, k) {
        (Coef::Poly(p), Dom::Poly(r)) => {
            assert_eq!(&p.ring, r);
            for c in p.terms.values() {
                check_coefficient(c, &r.dom);
            }
        }
        (Coef::Frac(p), Dom::Frac(r)) => {
            assert_eq!(&p.ring, r);
            for c in p.numer.terms.values().chain(p.denom.terms.values()) {
                check_coefficient(c, &r.dom);
            }
        }
        (Coef::Real(_, p), Dom::RR(q)) | (Coef::Cplx(_, p), Dom::CC(q)) => {
            assert_eq!(p, q);
        }
        _ => panic!("coefficient {a:?} does not belong to {k:?}"),
    }
}

#[test]
fn real_composite_ring_and_field_factors_stay_in_the_input_domain() {
    for ground in [Dom::RR(20), Dom::RR(53), Dom::RR(103), Dom::RR(203)] {
        let ring = PolyRing::new(vec![Gen::named("y")], ground.clone());
        let y = Coef::Poly(Arc::new(SPoly::generator(&ring, 0)));
        for k in [Dom::Poly(ring.clone()), Dom::Frac(ring.clone())] {
            let y = k.convert_from(&y, &Dom::Poly(ring.clone())).unwrap();
            let half = k.quo(&k.one(), &k.from_int(2)).unwrap();
            for variables in [1, 2] {
                let outer = PolyRing::new(
                    (0..variables)
                        .map(|i| Gen::named(&format!("x{i}")))
                        .collect(),
                    k.clone(),
                );
                let x = SPoly::generator(&outer, 0);
                let y = SPoly::ground(&outer, y.clone());
                let mut f = x.add(&y).square().mul(&x.sub(&y)).mul_ground(&half);
                if variables == 2 {
                    f = f.mul(&SPoly::generator(&outer, 1).add(&SPoly::one(&outer)));
                }
                let u = variables - 1;
                let dense = f.to_dense();
                let (c, factors) = dmp_factor_list(&dense, u, &k).unwrap();
                check_coefficient(&c, &k);
                assert!(!factors.is_empty());
                let mut reconstructed = dmp_ground(&c, u);
                for (factor, multiplicity) in factors {
                    for (_, a) in dmp_to_dict(&factor, u) {
                        check_coefficient(&a, &k);
                    }
                    reconstructed = dmp_mul(
                        &reconstructed,
                        &dmp_pow(&factor, multiplicity, u, &k),
                        u,
                        &k,
                    );
                }
                assert_eq!(
                    reconstructed,
                    dense,
                    "{} in {variables} variables",
                    k.name()
                );
                // Content, zero and monomial-only paths must convert too.
                for simple in [SPoly::zero(&outer), x.square().mul_ground(&half)] {
                    let (c, factors) = dmp_factor_list(&simple.to_dense(), u, &k).unwrap();
                    check_coefficient(&c, &k);
                    let mut product = dmp_ground(&k.one(), u);
                    for (f, m) in factors {
                        product = dmp_mul(&product, &dmp_pow(&f, m, u, &k), u, &k);
                    }
                    assert_eq!(dmp_mul_ground(&product, &c, u, &k), simple.to_dense());
                }
            }
        }
    }
}

#[test]
fn unsupported_complex_composite_factorization_keeps_its_boundary() {
    use bela_polys::domain::PolyError;
    let ring = PolyRing::new(vec![Gen::named("y")], Dom::CC(53));
    for k in [Dom::Poly(ring.clone()), Dom::Frac(ring)] {
        let outer = PolyRing::new(vec![Gen::named("x")], k.clone());
        let x = SPoly::generator(&outer, 0);
        let f = x.square().sub(&SPoly::one(&outer));
        let result = dmp_factor_list(&f.to_dense(), 0, &k);
        assert!(matches!(
            result,
            Err(PolyError::Type(_) | PolyError::Domain(_))
        ));
    }
}

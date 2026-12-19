use super::*;
use crate::domain::{Dom, wide};
use crate::rings::{Gen, NamedGen};

#[test]
fn signed_monomials_preserve_native_arithmetic_and_promotion() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let p = BigPoly::from_terms(
        &ring,
        [
            (vec![BigInt::from(-2)], ring.dom.one()),
            (vec![BigInt::from(1)], ring.dom.from_int(2)),
        ],
    );
    assert!(p.to_machine().is_none());
    assert!(!p.is_generator());
    let q = BigPoly::from_terms(&ring, [(vec![BigInt::from(2)], ring.dom.one())]);
    let product = p.mul(&q);
    let expected = SPoly::one(&ring).add(
        &SPoly::generator(&ring, 0)
            .pow(3)
            .mul_ground(&ring.dom.from_int(2)),
    );
    assert_eq!(product.to_machine().unwrap(), expected);
    let domain = Dom::Poly(ring.clone());
    assert_eq!(
        domain.mul(&wide::pack_polynomial(p.clone()), &wide::pack_polynomial(q)),
        Coef::Poly(Arc::new(expected))
    );
    assert!(p.sub(&p).is_zero());
    assert_eq!(p.pow(2), p.mul(&p));
    // A negative power must not enter unsigned modular powering.
    assert!(!p.proven_coprime(&BigPoly::one(&ring)).unwrap());
}

#[test]
fn zero_lcm_is_zero_in_small_and_wide_storage() {
    for domain in [Dom::ZZ, Dom::QQ] {
        let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], domain);
        let z = SPoly::zero(&ring);
        let x = SPoly::generator(&ring, 0);
        assert!(z.lcm(&z).unwrap().is_zero());
        assert!(x.lcm(&z).unwrap().is_zero());
        assert!(z.lcm(&x).unwrap().is_zero());
        let z = BigPoly::zero(&ring);
        let x = BigPoly::from_small(&x);
        assert!(z.lcm(&z).unwrap().is_zero());
        assert!(x.lcm(&z).unwrap().is_zero());
        assert!(z.lcm(&x).unwrap().is_zero());
    }
}

#[test]
fn mixed_signed_degree_one_is_not_a_generator() {
    let ring = PolyRing::new(
        vec![
            Gen(Arc::new(NamedGen("x".into()))),
            Gen(Arc::new(NamedGen("y".into()))),
        ],
        Dom::QQ,
    );
    let p = BigPoly::from_terms(
        &ring,
        [(vec![BigInt::from(-1), BigInt::from(2)], ring.dom.one())],
    );
    assert!(!p.is_generator());
    assert!(p.to_machine().is_none());
}

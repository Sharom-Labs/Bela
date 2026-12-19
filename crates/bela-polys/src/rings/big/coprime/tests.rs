use super::*;
use crate::rings::{Gen, NamedGen};
use std::sync::Arc;

#[test]
fn sparse_certificates_keep_degree_and_coefficient_work_bounded() {
    for k in [Dom::ZZ, Dom::QQ, Dom::RR(53), Dom::CC(53)] {
        let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], k.clone());
        let n = (BigInt::one() << 128usize) + 1u8;
        let polynomial = |terms: Vec<(BigInt, Coef)>| {
            BigPoly::from_terms(&ring, terms.into_iter().map(|(e, c)| (vec![e], c)))
        };
        let g = polynomial(vec![(1u8.into(), k.one()), (0u8.into(), k.one())]);
        let f = polynomial(vec![
            (n.clone(), k.one()),
            (2u8.into(), k.one()),
            (1u8.into(), k.one()),
        ]);
        assert!(f.proven_coprime(&g).unwrap());
        assert!(crate::fields::BigFrac::new(f, g.clone()).is_ok());
        let noncoprime = polynomial(vec![(n.clone(), k.one()), (0u8.into(), k.one())]);
        assert!(!noncoprime.proven_coprime(&g).unwrap());
        let denominator = polynomial(vec![(n.clone(), k.one()), (1u8.into(), k.one())]);
        let x = polynomial(vec![(1u8.into(), k.one())]);
        let numerator = BigPoly::one(&ring).add(&x.mul(&denominator));
        assert!(numerator.proven_coprime(&denominator).unwrap());
        assert!(crate::fields::BigFrac::new(numerator, denominator).is_ok());
        let explosive = polynomial(vec![(1u8.into(), k.one()), (0u8.into(), k.from_int(-2))]);
        assert!(!noncoprime.proven_coprime(&explosive).unwrap());
    }
}

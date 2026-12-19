use super::*;
#[test]
fn source_number_equality_converts_before_reducing() {
    let field = FFDom::new(5.into(), true);
    let one = BigInt::from(1);
    for n in [1, 6, -4] {
        assert!(field.equals_number(&one, &ComparisonNumber::Integer(n.into())));
    }
    for f in [1.0, 6.0, -4.0] {
        assert!(field.equals_number(&one, &ComparisonNumber::Float(f)));
    }
    for f in [1.5, f64::INFINITY, f64::NAN] {
        assert!(!field.equals_number(&one, &ComparisonNumber::Float(f)));
    }
}
use std::collections::hash_map::DefaultHasher;

#[test]
fn primality_is_lazy_and_does_not_change_residue_ring_identity() {
    for (modulus, prime) in [
        ((BigInt::one() << 127usize) - BigInt::one(), true),
        (BigInt::from(15), false),
    ] {
        let ring = FFDom::new(modulus.clone(), true);
        let hash = |f: &FFDom| {
            let mut h = DefaultHasher::new();
            f.hash(&mut h);
            h.finish()
        };
        let before = hash(&ring);
        let other = FFDom::new(modulus, false);
        assert_eq!(ring.reduce(&(-1).into()), &ring.p - 1);
        assert_eq!(ring.prime.get(), None);
        assert_eq!(ring, other);
        assert_eq!(ring.is_field(), prime);
        assert_eq!(ring.prime.get(), Some(&prime));
        assert_eq!(ring.clone().is_field(), prime);
        assert_eq!(hash(&ring), before);
        assert_eq!(ring, other);
        assert_eq!(other.prime.get(), None);
    }
}

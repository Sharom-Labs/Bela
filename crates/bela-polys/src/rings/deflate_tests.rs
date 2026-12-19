//! Variadic deflation uses the same exponent arithmetic as pair deflation.
use super::*;

#[test]
fn arbitrary_arity_deflation_roundtrips_and_preserves_each_parent() {
    let symbols = || vec![Gen(Arc::new(NamedGen("x".into())))];
    let first = PolyRing::new(symbols(), Dom::ZZ);
    let second = PolyRing::new(symbols(), Dom::ZZ);
    let make = |ring: &Arc<PolyRing>, n| SPoly::from_terms(ring, [(vec![n], Coef::Int(1.into()))]);
    let f = make(&first, 6);
    let g = make(&second, 9);
    let h = make(&first, 15);
    let (j, polys) = f.deflate_many(&[g.clone(), h.clone()]);
    assert_eq!(j, vec![3]);
    assert_eq!(polys.len(), 3);
    for (original, deflated) in [&f, &g, &h].into_iter().zip(&polys) {
        assert!(Arc::ptr_eq(&original.ring, &deflated.ring));
        assert!(deflated.inflate(&j) == *original);
    }
    let (pair_j, pair_f, pair_g) = f.deflate(&g);
    let (multi_j, multi) = f.deflate_many(&[g]);
    assert_eq!(pair_j, multi_j);
    assert!(pair_f == multi[0]);
    assert!(pair_g == multi[1]);
    let zero = SPoly::zero(&first);
    let (j, zeros) = zero.deflate_many(&[zero.clone(), zero.clone()]);
    assert_eq!(j, vec![1]);
    assert!(zeros.iter().all(SPoly::is_zero));
}

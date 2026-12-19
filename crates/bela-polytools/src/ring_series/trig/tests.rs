use super::*;
use std::sync::Arc;
use bela_polys::domain::Dom;
use bela_polys::rings::{Gen, NamedGen, PolyRing, SPoly};

#[test]
fn zero_series_has_unit_even_terms() {
    crate::test_support::install_subsystems();
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let zero = SPoly::zero(&ring);
    let one = SPoly::one(&ring);
    let precision = Q::from_integer(5);
    assert_eq!(rs_cosh(&zero, 0, precision).unwrap(), one);
    assert_eq!(
        rs_cos_sin(&zero, 0, precision).unwrap(),
        (one.clone(), zero.clone())
    );
    assert_eq!(rs_cosh_sinh(&zero, 0, precision).unwrap(), (one, zero));
}

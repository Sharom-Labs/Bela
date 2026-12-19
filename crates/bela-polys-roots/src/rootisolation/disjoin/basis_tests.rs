use super::*;
use bela_polys::densearith::{dup_mul, dup_pow};

#[test]
fn edge_basis_preserves_shared_factor_multiplicities() {
    bela_polys_factor::install();
    let ints = |values: &[i64]| {
        values
            .iter()
            .map(|&x| Coef::Int(x.into()))
            .collect::<Vec<_>>()
    };
    let h = ints(&[1, 0, -2]);
    let a = dup_mul(&dup_pow(&h, 2, &Dom::ZZ), &ints(&[1, -3]), &Dom::ZZ);
    let b = dup_mul(&dup_pow(&h, 3, &Dom::ZZ), &ints(&[1, 1]), &Dom::ZZ);
    let polys = [a, b];
    let lo = BigRational::from_integer((-10).into());
    let hi = BigRational::from_integer(10.into());
    let actual = isolate_edge_basis(&polys, &Dom::ZZ, &lo, &hi).unwrap();
    let expected =
        dup_isolate_real_roots_list_basis(&polys, &Dom::ZZ, None, Some(&lo), Some(&hi), true, true)
            .unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual.len(), 4);
    assert_eq!(actual.iter().filter(|r| r.indices.len() == 2).count(), 2);
}

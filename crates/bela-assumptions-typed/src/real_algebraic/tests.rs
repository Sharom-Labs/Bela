use super::*;
use proptest::prelude::*;

fn root(coefficients: &[i32], index: usize) -> RealAlg {
    bela_polys_factor::install();
    let coefficients: Vec<_> = coefficients.iter().copied().map(BigInt::from).collect();
    RealAlg::try_from_root(&coefficients, index, None, None)
        .unwrap()
        .unwrap()
}

#[test]
fn the_same_root_of_different_polynomials_has_the_same_value() {
    let positive = root(&[1, 0, -2], 1);
    // -2*(x²-2)*(x-5), with redundant leading zero.
    let from_product = root(&[0, -2, 10, 4, -20], 1);
    assert_eq!(positive.compare(&from_product).unwrap(), Ordering::Equal);
    assert_eq!(
        root(&[1, 0, -2], 0).compare(&from_product).unwrap(),
        Ordering::Less
    );
    assert_eq!(
        root(&[1, -2, 1], 0)
            .compare_rational(&BigRational::from_integer(1.into()))
            .unwrap(),
        Ordering::Equal
    );
}

#[test]
fn cap_refuses_large_input_without_claiming_an_order() {
    bela_polys_factor::install();
    let p = [3.into(), 0.into(), (-2).into()];
    assert!(
        RealAlg::try_from_root(&p, 1, Some(1), None)
            .unwrap()
            .is_none()
    );
    assert!(
        RealAlg::try_from_root(&p, 1, None, Some(1))
            .unwrap()
            .is_none()
    );
    assert!(RealAlg::try_from_root(&p, 2, Some(2), Some(2)).is_err());
}

#[test]
fn comparing_overlapping_enclosures_is_interruptible() {
    let a = root(&[1, 0, -2], 1);
    let b = root(&[1, 0, -3], 1);
    let (result, exhausted) = interrupt::with_work_limit(0, || a.compare(&b));
    assert!(result.is_err());
    assert!(exhausted);
    assert_eq!(a.compare(&b).unwrap(), Ordering::Less);
}

#[test]
fn rounding_detects_the_integer_boundary_that_float_rounding_would_erase() {
    bela_polys_factor::install();
    let n = BigInt::from(1) << 100_u32;
    let polynomial = [1.into(), 0.into(), BigInt::from(1) - &n * &n];
    let positive = RealAlg::try_from_root(&polynomial, 1, None, None)
        .unwrap()
        .unwrap();
    let negative = RealAlg::try_from_root(&polynomial, 0, None, None)
        .unwrap()
        .unwrap();
    assert_eq!(positive.floor_ceil().unwrap(), (&n - 1, n.clone()));
    assert_eq!(negative.floor_ceil().unwrap(), (-&n, 1 - &n));
    assert_eq!(
        root(&[3, 7], 0).floor_ceil().unwrap(),
        ((-3).into(), (-2).into())
    );
}

proptest! {
    #[test]
    fn square_roots_compare_by_their_squares(a in 1_i32..50, b in 1_i32..50, n in 0_i32..80, d in 1_i32..20) {
        let x = root(&[1, 0, -a], 1);
        let y = root(&[1, 0, -b], 1);
        let rational = BigRational::new(n.into(), d.into());
        prop_assert_eq!(x.compare(&y).unwrap(), a.cmp(&b));
        prop_assert_eq!(x.compare_rational(&rational).unwrap(), (a*d*d).cmp(&(n*n)));
        let (floor, ceil) = x.floor_ceil().unwrap();
        let (lo, hi): (i32, i32) = (floor.clone().try_into().unwrap(), ceil.clone().try_into().unwrap());
        prop_assert!(lo*lo <= a && a < (lo+1)*(lo+1));
        prop_assert!((hi-1)*(hi-1) < a && a <= hi*hi);
        prop_assert_eq!(root(&[1, 0, -a], 0).floor_ceil().unwrap(), (-ceil, -floor));
    }
}

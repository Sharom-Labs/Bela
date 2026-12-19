use super::*;
use num_bigint::BigInt;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

fn radical(n: i64) -> ExactReal {
    bela_polys_factor::install();
    let p = [BigInt::from(1), BigInt::from(0), BigInt::from(-n)];
    ExactReal::algebraic(RealAlg::try_from_root(&p, 1, None, None).unwrap().unwrap())
}

#[test]
fn same_pi_coefficient_cancels_without_using_its_precision_budget() {
    let a = radical(2).shift_pi(q(1, 3));
    let b = ExactReal::rational(q(3, 2)).shift_pi(q(1, 3));
    assert_eq!(a.compare(&b, Some(0)).unwrap(), Ordering::Less);
    let a_again = radical(2).shift_pi(q(1, 6)).shift_pi(q(1, 6));
    assert_eq!(a.compare(&a_again, Some(0)).unwrap(), Ordering::Equal);
}

#[test]
fn mixed_endpoints_resolve_even_when_the_initial_enclosures_overlap() {
    // √3 - √2 > 1.732 - 1.415 = .317 (check by squaring), while
    // π/10 < 22/70 < .315. Thus √2 + π < √3 + 9π/10.
    let a = radical(2).shift_pi(q(1, 1));
    let b = radical(3).shift_pi(q(9, 10));
    assert_eq!(a.compare(&b, Some(64)).unwrap(), Ordering::Less);
    assert_eq!(b.compare(&a, Some(64)).unwrap(), Ordering::Greater);
    assert!(matches!(
        a.compare(&b, Some(0)),
        Err(ExactRealOrderError::Pi(PiComparisonError::PrecisionLimit))
    ));
    let (result, exhausted) = interrupt::with_work_limit(0, || a.compare(&b, None));
    assert!(matches!(
        result,
        Err(ExactRealOrderError::Pi(PiComparisonError::Interrupted))
    ));
    assert!(exhausted);
}

#[test]
fn mixed_endpoints_can_be_compared_with_rational_bounds() {
    // 7/5 < √2 < 10/7 and 31/10 < π < 22/7.
    let a = radical(2).shift_pi(q(1, 1));
    assert_eq!(
        a.compare(&ExactReal::rational(q(9, 2)), None).unwrap(),
        Ordering::Greater
    );
    assert_eq!(
        a.compare(&ExactReal::rational(q(23, 5)), None).unwrap(),
        Ordering::Less
    );
    assert_eq!(a.floor_ceil(Some(64)).unwrap(), (4.into(), 5.into()));
    let negative = radical(2).shift_pi(q(-1, 1));
    assert_eq!(
        negative
            .compare(&ExactReal::rational(q(-8, 5)), None)
            .unwrap(),
        Ordering::Less
    );
    assert_eq!(
        negative.floor_ceil(Some(64)).unwrap(),
        ((-2).into(), (-1).into())
    );
}

#[test]
fn mixed_rounding_does_not_round_a_nearby_algebraic_endpoint_to_an_integer() {
    bela_polys_factor::install();
    // A < π < A + 10^-40. For N=2^100, the distance between
    // √(N²-1) and N exceeds 1/(2N), so √(N²-1) - A + π is still < N.
    let numerator: BigInt = "31415926535897932384626433832795028841971".parse().unwrap();
    let denominator = BigInt::from(10).pow(40);
    let n = BigInt::from(1) << 100_u32;
    let polynomial = [
        &denominator * &denominator,
        2 * &numerator * &denominator,
        &numerator * &numerator - (&n * &n - 1) * &denominator * &denominator,
    ];
    let constant = RealAlg::try_from_root(&polynomial, 1, None, None)
        .unwrap()
        .unwrap();
    let endpoint = ExactReal::algebraic(constant).shift_pi(q(1, 1));
    assert!(matches!(
        endpoint.floor_ceil(Some(64)),
        Err(ExactRealOrderError::Pi(PiComparisonError::PrecisionLimit))
    ));
    assert_eq!(endpoint.floor_ceil(Some(256)).unwrap(), (&n - 1, n));
}

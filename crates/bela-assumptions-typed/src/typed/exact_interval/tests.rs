use super::*;
use crate::real_algebraic::RealAlg;
use crate::typed::PiComparisonError;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

fn integer(n: i64) -> ExactReal {
    ExactReal::rational(q(n, 1))
}

fn sqrt2() -> ExactReal {
    bela_polys_factor::install();
    ExactReal::algebraic(
        RealAlg::try_from_root(&[1.into(), 0.into(), (-2).into()], 1, None, None)
            .unwrap()
            .unwrap(),
    )
}

#[test]
fn project_between_an_open_integer_and_an_irrational_endpoint() {
    // 3 < π < 4, so the only integer in (1, 1 + π/2) is 2.
    let hi = integer(1).shift_pi(q(1, 2));
    let interval = ExactInterval::new(Bound::Open(integer(1)), Bound::Open(hi), Some(64))
        .unwrap()
        .unwrap();
    let integers = interval.integer_points(Some(64)).unwrap().unwrap();
    for n in 0..=3 {
        assert_eq!(interval.contains(&integer(n), Some(64)).unwrap(), n == 2);
        assert_eq!(integers.contains(&q(n, 1)), n == 2);
    }
}

#[test]
fn nonempty_irrational_interval_can_contain_no_integer() {
    // 1 < π/3 < sqrt(2) < 2, e.g. using 3 < π < 22/7 and 7/5 < sqrt(2).
    let lo = integer(0).shift_pi(q(1, 3));
    let interval = ExactInterval::new(Bound::Open(lo), Bound::Closed(sqrt2()), Some(64))
        .unwrap()
        .unwrap();
    assert!(interval.contains(&sqrt2(), Some(64)).unwrap());
    assert!(interval.integer_points(Some(64)).unwrap().is_none());
}

#[test]
fn intersection_keeps_an_irrational_endpoint_only_if_both_inputs_do() {
    let pi = integer(0).shift_pi(q(1, 1));
    let a = ExactInterval::new(Bound::Open(sqrt2()), Bound::Closed(pi.clone()), Some(64))
        .unwrap()
        .unwrap();
    let broader = ExactInterval::new(Bound::Closed(sqrt2()), Bound::PosInf, Some(64))
        .unwrap()
        .unwrap();
    let intersection = broader.meet(&a, Some(64)).unwrap().unwrap();
    assert!(!intersection.contains(&sqrt2(), Some(0)).unwrap());
    assert!(intersection.contains(&pi, Some(64)).unwrap());

    let at_and_above = ExactInterval::new(Bound::Closed(pi.clone()), Bound::PosInf, Some(0))
        .unwrap()
        .unwrap();
    let strictly_above = ExactInterval::new(Bound::Open(pi.clone()), Bound::PosInf, Some(0))
        .unwrap()
        .unwrap();
    let seam = intersection.meet(&at_and_above, Some(64)).unwrap().unwrap();
    assert!(seam.contains(&pi, Some(0)).unwrap());
    assert!(!seam.contains(&integer(4), Some(64)).unwrap());
    assert!(
        intersection
            .meet(&strictly_above, Some(64))
            .unwrap()
            .is_none()
    );
}

#[test]
fn choose_a_dyadic_inside_a_thin_interval_with_irrational_bounds() {
    bela_polys_factor::install();
    use num_bigint::BigInt;
    let den = BigInt::from(1) << 65_u32;
    let num = 2 * &den + 1;
    let upper_sq = Q::new(num, den);
    let polynomial = [upper_sq.denom().clone(), 0.into(), -upper_sq.numer()];
    let hi = ExactReal::algebraic(
        RealAlg::try_from_root(&polynomial, 1, None, None)
            .unwrap()
            .unwrap(),
    );
    let interval = ExactInterval::new(Bound::Open(sqrt2()), Bound::Open(hi), Some(0))
        .unwrap()
        .unwrap();
    let witness = interval.witness(Some(0)).unwrap();
    let x = witness.as_rational().unwrap();
    assert!(x > &q(0, 1));
    let square = x * x;
    assert!(q(2, 1) < square && square < upper_sq);
    let d = x.denom();
    assert_eq!(d & (d - BigInt::from(1)), 0.into());
}

#[test]
fn equality_and_an_exhausted_budget_have_distinct_outcomes() {
    let pi = integer(0).shift_pi(q(1, 1));
    let same_pi = integer(0).shift_pi(q(1, 2)).shift_pi(q(1, 2));
    assert!(
        ExactInterval::new(
            Bound::Closed(pi.clone()),
            Bound::Open(same_pi.clone()),
            Some(0)
        )
        .unwrap()
        .is_none()
    );
    let singleton = ExactInterval::new(Bound::Closed(pi.clone()), Bound::Closed(same_pi), Some(0))
        .unwrap()
        .unwrap();
    assert!(singleton.contains(&pi, Some(0)).unwrap());
    let witness = singleton.witness(Some(0)).unwrap();
    assert!(witness.as_rational().is_none());
    assert_eq!(witness.compare(&pi, Some(0)).unwrap(), Equal);
    assert!(matches!(
        singleton.integer_points(Some(0)),
        Err(ExactRealOrderError::Pi(PiComparisonError::PrecisionLimit))
    ));
    assert!(singleton.integer_points(Some(64)).unwrap().is_none());
}

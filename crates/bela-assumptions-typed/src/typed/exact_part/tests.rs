use super::*;
use crate::real_algebraic::RealAlg;
use crate::typed::PiComparisonError;
use num_rational::BigRational as Q;

fn integer(n: i64) -> ExactReal {
    ExactReal::rational(Q::from_integer(n.into()))
}

fn sqrt2() -> ExactReal {
    bela_polys_factor::install();
    ExactReal::algebraic(
        RealAlg::try_from_root(&[1.into(), 0.into(), (-2).into()], 1, None, None)
            .unwrap()
            .unwrap(),
    )
}

fn pi() -> ExactReal {
    integer(0).shift_pi(Q::from_integer(1.into()))
}

#[test]
fn exact_holes_exclude_members_but_only_integer_holes_survive_lattice_projection() {
    let part = ExactPart::new(
        Bound::Closed(integer(-1)),
        Bound::Closed(integer(4)),
        [
            pi(),
            integer(4),
            sqrt2(),
            integer(0),
            pi(),
            integer(-1),
            integer(2),
            integer(5),
        ],
        Some(64),
    )
    .unwrap()
    .unwrap();
    assert!(!part.contains(&pi(), Some(64)).unwrap());
    assert!(!part.contains(&sqrt2(), Some(64)).unwrap());
    assert!(
        part.contains(&ExactReal::rational(Q::new(3.into(), 2.into())), Some(64))
            .unwrap()
    );
    let projected = part.integer_points(Some(64)).unwrap().unwrap();
    for n in -2..=5 {
        let wanted = n == 1 || n == 3;
        assert_eq!(part.contains(&integer(n), Some(64)).unwrap(), wanted);
        assert_eq!(projected.contains(&Q::from_integer(n.into())), wanted);
    }
}

#[test]
fn meet_turns_holes_into_open_endpoints_and_retains_the_remaining_holes() {
    let r = |n, d| ExactReal::rational(Q::new(n, d));
    let a = ExactPart::new(
        Bound::Closed(integer(0)),
        Bound::Closed(integer(4)),
        [pi(), r(15.into(), 4.into()), integer(2)],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let b = ExactPart::new(
        Bound::Closed(pi()),
        Bound::Closed(integer(5)),
        [integer(4), r(7.into(), 2.into())],
        Some(64),
    )
    .unwrap()
    .unwrap();
    for result in [a.meet(&b, Some(64)), b.meet(&a, Some(64))] {
        let part = result.unwrap().unwrap();
        assert!(part.contains(&r(17.into(), 5.into()), Some(64)).unwrap());
        for excluded in [
            pi(),
            integer(4),
            r(15.into(), 4.into()),
            r(7.into(), 2.into()),
        ] {
            assert!(!part.contains(&excluded, Some(64)).unwrap());
        }
        assert!(part.integer_points(Some(64)).unwrap().is_none());
    }
}

#[test]
fn excluding_the_only_irrational_point_empties_a_singleton() {
    assert!(
        ExactPart::new(Bound::Closed(pi()), Bound::Closed(pi()), [pi()], Some(0))
            .unwrap()
            .is_none()
    );
}

#[test]
fn uncertified_order_does_not_remove_a_hole_from_the_set() {
    let outcome = ExactPart::new(Bound::NegInf, Bound::PosInf, [pi(), sqrt2()], Some(0));
    assert!(matches!(
        outcome,
        Err(ExactRealOrderError::Pi(PiComparisonError::PrecisionLimit))
    ));
}

use super::*;
use crate::real_algebraic::RealAlg;
use num_rational::BigRational as Q;
use proptest::prelude::*;

fn q(n: i32, d: i32) -> Q {
    Q::new(n.into(), d.into())
}

fn integer(n: i32) -> ExactReal {
    ExactReal::rational(q(n, 1))
}

fn pi() -> ExactReal {
    integer(0).shift_pi(q(1, 1))
}

#[test]
fn union_restores_holes_covered_by_either_operand() {
    bela_polys_factor::install();
    let sqrt2 = ExactReal::algebraic(
        RealAlg::try_from_root(&[1.into(), 0.into(), (-2).into()], 1, None, None)
            .unwrap()
            .unwrap(),
    );
    let a = ExactPart::new(
        Bound::Closed(integer(0)),
        Bound::Closed(pi()),
        [sqrt2.clone(), integer(2)],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let b = ExactPart::new(
        Bound::Closed(integer(2)),
        Bound::Closed(integer(4)),
        [integer(3)],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let set = ExactRealSet::new([b, a], Some(64)).unwrap().unwrap();
    assert!(!set.contains(&sqrt2, Some(64)).unwrap());
    for n in -1..=5 {
        assert_eq!(
            set.contains(&integer(n), Some(64)).unwrap(),
            (0..=4).contains(&n)
        );
    }
}

#[test]
fn touching_open_ends_remain_an_exclusion_at_the_exact_seam() {
    let a = ExactPart::new(Bound::Open(integer(0)), Bound::Open(pi()), [], Some(64))
        .unwrap()
        .unwrap();
    let b = ExactPart::new(Bound::Open(pi()), Bound::Open(integer(5)), [], Some(64))
        .unwrap()
        .unwrap();
    let set = ExactRealSet::new([b, a], Some(64)).unwrap().unwrap();
    assert!(!set.contains(&pi(), Some(64)).unwrap());
    assert!(set.contains(&integer(3), Some(64)).unwrap());
    assert!(set.contains(&integer(4), Some(64)).unwrap());
}

#[test]
fn equivalent_nonrational_unions_are_the_same_set_key() {
    bela_polys_factor::install();
    let root = |coefficients: &[num_bigint::BigInt], index| {
        ExactReal::algebraic(
            RealAlg::try_from_root(coefficients, index, None, None)
                .unwrap()
                .unwrap(),
        )
    };
    let a = root(&[1.into(), 0.into(), (-2).into()], 1);
    // The same root of -2*(x² - 2)*(x - 5), and a rational root 4
    // represented by the linear factor 2*x - 8.
    let a_again = root(&[(-2).into(), 10.into(), 4.into(), (-20).into()], 1);
    let four = root(&[2.into(), (-8).into()], 0);
    let part =
        |lo, hi, holes: Vec<ExactReal>| ExactPart::new(lo, hi, holes, Some(64)).unwrap().unwrap();
    let whole = ExactRealSet::new(
        [part(
            Bound::Closed(a.clone()),
            Bound::Closed(integer(4)),
            vec![pi()],
        )],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let decomposed = ExactRealSet::new(
        [
            part(Bound::Open(pi()), Bound::Closed(four), vec![]),
            part(Bound::Closed(a_again), Bound::Open(pi()), vec![]),
        ],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let full = ExactRealSet::new(
        [part(Bound::Closed(a), Bound::Closed(integer(4)), vec![])],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let memo = std::collections::HashSet::from([whole.clone()]);
    assert!(memo.contains(&decomposed));
    assert!(!memo.contains(&full));
    assert!(whole.is_subset(&decomposed, Some(0)).unwrap());
    assert!(decomposed.is_subset(&full, Some(64)).unwrap());
    assert!(!full.is_subset(&whole, Some(64)).unwrap());
}

#[test]
fn shape_cap_keeps_a_sound_hull_and_the_original_exact_exclusions() {
    bela_polys_factor::install();
    let lo = ExactReal::algebraic(
        RealAlg::try_from_root(&[1.into(), 0.into(), (-2).into()], 1, None, None)
            .unwrap()
            .unwrap(),
    );
    let hi = integer(1).shift_pi(q(1, 1));
    let a = ExactPart::new(
        Bound::Open(lo.clone()),
        Bound::Closed(integer(2)),
        [ExactReal::rational(q(3, 2))],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let b = ExactPart::new(
        Bound::Closed(integer(3)),
        Bound::Open(hi.clone()),
        [pi()],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let set = ExactRealSet::new([b, a], Some(64)).unwrap().unwrap();
    assert!(matches!(
        set.cap_shape(Some(2), Some(2)).unwrap(),
        CappedExactRealSet::Exact(_)
    ));
    for (parts, holes) in [(Some(1), None), (None, Some(1)), (Some(0), Some(0))] {
        let CappedExactRealSet::Hull { hull, original } = set.cap_shape(parts, holes).unwrap()
        else {
            panic!("expected a hull fallback");
        };
        for excluded in [
            ExactReal::rational(q(3, 2)),
            ExactReal::rational(q(5, 2)),
            pi(),
        ] {
            assert!(hull.contains(&excluded, Some(64)).unwrap());
            assert!(!original.contains(&excluded, Some(64)).unwrap());
        }
        assert!(!hull.contains(&lo, Some(64)).unwrap());
        assert!(!hull.contains(&hi, Some(64)).unwrap());
        for contained in [integer(2), integer(3), integer(4)] {
            assert!(hull.contains(&contained, Some(64)).unwrap());
            assert!(original.contains(&contained, Some(64)).unwrap());
        }
    }
}

#[test]
fn sweep_keeps_holes_at_both_edges_and_in_later_overlaps() {
    let wide = ExactPart::new(
        Bound::Closed(integer(0)),
        Bound::Closed(integer(12)),
        [pi(), integer(4), integer(7), integer(8)],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let first = ExactPart::new(Bound::Closed(pi()), Bound::Closed(integer(4)), [], Some(64))
        .unwrap()
        .unwrap();
    let second = ExactPart::new(
        Bound::Closed(integer(7)),
        Bound::Closed(integer(10)),
        [],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let a = ExactRealSet::new([wide], Some(64)).unwrap().unwrap();
    let b = ExactRealSet::new([first, second], Some(64))
        .unwrap()
        .unwrap();
    for result in [a.meet(&b, Some(64)), b.meet(&a, Some(64))] {
        let set = result.unwrap().unwrap();
        assert!(
            set.contains(&ExactReal::rational(q(7, 2)), Some(64))
                .unwrap()
        );
        assert!(!set.contains(&pi(), Some(64)).unwrap());
        for n in 0..=12 {
            assert_eq!(
                set.contains(&integer(n), Some(64)).unwrap(),
                [9, 10].contains(&n)
            );
        }
    }
}

#[test]
fn witness_prefers_a_dyadic_and_avoids_the_first_hole() {
    let pi_point = ExactPart::new(Bound::Closed(pi()), Bound::Closed(pi()), [], Some(0))
        .unwrap()
        .unwrap();
    let singleton = ExactRealSet::new([pi_point.clone()], Some(0))
        .unwrap()
        .unwrap();
    assert!(singleton.witness(Some(0)).unwrap().as_rational().is_none());
    assert!(singleton.integer_points(Some(64)).unwrap().is_none());
    let interval = ExactPart::new(
        Bound::Open(integer(4)),
        Bound::Closed(integer(6)),
        [ExactReal::rational(q(9, 2)), integer(5)],
        Some(64),
    )
    .unwrap()
    .unwrap();
    let set = ExactRealSet::new([interval, pi_point], Some(64))
        .unwrap()
        .unwrap();
    let witness = set.witness(Some(64)).unwrap();
    let q_witness = witness.as_rational().unwrap();
    assert!(&q(4, 1) < q_witness && q_witness < &q(9, 2));
    let integers = set.integer_points(Some(64)).unwrap().unwrap();
    assert!(!integers.contains(&q(4, 1)) && !integers.contains(&q(5, 1)));
    assert!(integers.contains(&q(6, 1)));
}

type RawInterval = (i32, i32, bool, bool, i32);
fn intervals() -> impl Strategy<Value = Vec<RawInterval>> {
    prop::collection::vec(
        (
            -5_i32..5,
            1_i32..5,
            any::<bool>(),
            any::<bool>(),
            -5_i32..10,
        ),
        1..7,
    )
}

proptest! {
    #[test]
    fn shifted_unions_and_meets_match_the_original_membership(inputs in intervals(), other in intervals()) {
        // Shift every coordinate by the same π. Membership is determined
        // by the original rational offsets, independently of normalization.
        let shift = |offset| ExactReal::rational(offset).shift_pi(q(1, 1));
        let bound = |n, closed| if closed { Bound::Closed(shift(q(n, 1))) } else { Bound::Open(shift(q(n, 1))) };
        let build = |source: &[RawInterval]| {
            let parts = source.iter().map(|&(lo, len, closed_lo, closed_hi, hole)| {
                ExactPart::new(bound(lo, closed_lo), bound(lo + len, closed_hi), [shift(q(hole, 1))], Some(0)).unwrap().unwrap()
            });
            ExactRealSet::new(parts, Some(0)).unwrap().unwrap()
        };
        let (a, b) = (build(&inputs), build(&other));
        let meet = a.meet(&b, Some(0)).unwrap();
        let lattice = a.integer_points(Some(64)).unwrap();
        let mut inhabited = false;
        let mut all_left_in_right = true;
        for i in -12..=20 {
            let member = |source: &[RawInterval]| source.iter().any(|&(lo, len, closed_lo, closed_hi, hole)| {
                (i > 2*lo || (closed_lo && i == 2*lo))
                && (i < 2*(lo + len) || (closed_hi && i == 2*(lo + len)))
                && i != 2*hole
            });
            let point = shift(q(i, 2));
            prop_assert_eq!(a.contains(&point, Some(0)).unwrap(), member(&inputs));
            prop_assert_eq!(b.contains(&point, Some(0)).unwrap(), member(&other));
            let shared = member(&inputs) && member(&other);
            let represented = meet.as_ref().is_some_and(|s| s.contains(&point, Some(0)).unwrap());
            prop_assert_eq!(represented, shared);
            inhabited |= shared;
            all_left_in_right &= !member(&inputs) || member(&other);
        }
        prop_assert_eq!(meet.is_some(), inhabited);
        prop_assert_eq!(a.is_subset(&b, Some(0)).unwrap(), all_left_in_right);
        for n in -3..=14 {
            // π lies strictly between 3 and 4. Thus n-π and n-7/2 lie
            // inside the same cell cut by the integral offsets of inputs.
            let i = 2*n - 7;
            let expected = inputs.iter().any(|&(lo, len, _, _, _)| 2*lo < i && i < 2*(lo + len));
            prop_assert_eq!(lattice.as_ref().is_some_and(|set| set.contains(&q(n, 1))), expected);
        }
    }
}

use super::*;
use proptest::prelude::*;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

#[test]
fn touching_open_parts_have_a_single_hole_and_a_singleton_can_fill_it() {
    let zero = q(0, 1);
    let left = Part::new(Bound::NegInf, Bound::Open(zero.clone()), []).unwrap();
    let right = Part::new(Bound::Open(zero.clone()), Bound::PosInf, []).unwrap();
    let punctured = RealSet::new([right.clone(), left.clone()]).unwrap();
    let expect = Part::new(Bound::NegInf, Bound::PosInf, [zero.clone()]).unwrap();
    assert_eq!(punctured.parts(), &[expect]);
    assert!(!punctured.contains(&zero));
    let at_zero = Part::new(Bound::Closed(zero.clone()), Bound::Closed(zero.clone()), []).unwrap();
    assert!(
        punctured
            .meet(&RealSet::new([at_zero.clone()]).unwrap())
            .is_none()
    );
    let filled = RealSet::new([at_zero, left, right]).unwrap();
    assert_eq!(
        filled.parts(),
        &[Part::new(Bound::NegInf, Bound::PosInf, []).unwrap()]
    );
    assert!(filled.contains(&zero));
}

#[test]
fn intersections_open_punctured_ends_and_keep_holes_in_later_parts() {
    let line = RealSet::new([Part::new(Bound::NegInf, Bound::PosInf, [q(0, 1), q(3, 1)]).unwrap()])
        .unwrap();
    let left = Part::new(Bound::Closed(q(0, 1)), Bound::Closed(q(1, 1)), []).unwrap();
    let right = Part::new(Bound::Closed(q(2, 1)), Bound::Closed(q(4, 1)), []).unwrap();
    let original = RealSet::new([left, right]).unwrap();
    let meet = line.meet(&original).unwrap();
    assert_eq!(meet.parts()[0].lower(), &Bound::Open(q(0, 1)));
    assert_eq!(meet.parts()[1].holes(), &[q(3, 1)]);
    assert!(!meet.contains(&q(3, 1)));
    assert!(!meet.contains(&q(3, 2)));
    assert!(meet.contains(&q(1, 2)));
    assert!(meet.contains(&q(4, 1)));
    assert!(meet.hull().contains(&q(3, 2)));
}

#[test]
fn witness_uses_an_open_cell_even_when_all_its_bounds_round_together() {
    let lo = q(-1, 3);
    let delta = BigRational::new(1.into(), BigInt::from(1) << 180_u32);
    let hole = &lo + &delta;
    let hi = &hole + &delta;
    let point = q(-2, 3);
    let lonely = Part::new(Bound::Closed(point.clone()), Bound::Closed(point), []).unwrap();
    let narrow = Part::new(Bound::Open(lo.clone()), Bound::Open(hi), [hole.clone()]).unwrap();
    let set = RealSet::new([lonely, narrow]).unwrap();
    let x = set.rational_witness().unwrap();
    assert!(lo < x && x < hole);
}

#[test]
fn witness_of_a_singleton_preserves_a_nondyadic_coordinate() {
    let r = q(2, 3);
    let part = Part::new(Bound::Closed(r.clone()), Bound::Closed(r.clone()), []).unwrap();
    let set = RealSet::new([part]).unwrap();
    assert_eq!(set.rational_witness().unwrap(), r);
}

fn integer_points(
    lo: Bound,
    hi: Bound,
    holes: impl IntoIterator<Item = BigRational>,
) -> Option<IntegerSet> {
    RealSet::new([Part::new(lo, hi, holes).unwrap()])
        .unwrap()
        .integer_points()
}

#[test]
fn integer_projection_rounds_open_and_fractional_bounds_inward() {
    let only_minus_one = integer_points(Bound::Open(q(-7, 5)), Bound::Open(q(0, 1)), []).unwrap();
    assert!(only_minus_one.contains(&q(-1, 1)));
    assert!(!only_minus_one.contains(&q(-2, 1)));
    assert!(!only_minus_one.contains(&q(0, 1)));
    assert_eq!(only_minus_one.witness(), q(-1, 1));
    assert!(integer_points(Bound::Open(q(1, 5)), Bound::Open(q(4, 5)), []).is_none());
    assert!(
        integer_points(
            Bound::Open(q(-1, 2)),
            Bound::Open(q(3, 2)),
            [q(0, 1), q(1, 1)]
        )
        .is_none()
    );
}

#[test]
fn integer_projection_has_equal_values_for_split_and_punctured_ranges() {
    for last in [3, 4] {
        let points = [0, 1, last]
            .map(|n| Part::new(Bound::Closed(q(n, 1)), Bound::Closed(q(n, 1)), []).unwrap());
        let split = RealSet::new(points).unwrap().integer_points().unwrap();
        let punctured = integer_points(
            Bound::Closed(q(-1, 2)),
            Bound::Closed(q(2 * last + 1, 2)),
            [q(3, 2)].into_iter().chain((2..last).map(|n| q(n, 1))),
        )
        .unwrap();
        assert_eq!(split, punctured);
        assert!(!split.contains(&q(1, 2)));
        assert!(!split.contains(&q(2, 1)));
    }
}

#[test]
fn a_punctured_integer_line_has_an_integer_witness_outside_its_holes() {
    let holes = [q(-1, 1), q(0, 1), q(1, 1)];
    for excluded in [&holes[1..2], &holes[..]] {
        let set = integer_points(Bound::NegInf, Bound::PosInf, excluded.iter().cloned()).unwrap();
        let point = set.witness();
        assert!(point.is_integer() && !excluded.contains(&point));
    }
}

#[test]
fn intersecting_integer_refinements_declines_a_real_overlap_without_integers() {
    let a = integer_points(Bound::Closed(q(0, 1)), Bound::Closed(q(2, 1)), [q(1, 1)]).unwrap();
    let b = integer_points(Bound::Closed(q(1, 1)), Bound::Closed(q(3, 1)), [q(2, 1)]).unwrap();
    assert!(a.meet(&b).is_none());
}

#[derive(Debug)]
struct Interval {
    lo: Option<BigRational>,
    hi: Option<BigRational>,
    lo_closed: bool,
    hi_closed: bool,
    holes: Vec<BigRational>,
}

impl Interval {
    fn part(&self) -> Option<Part> {
        let bound = |x: &BigRational, closed| {
            if closed {
                Bound::Closed(x.clone())
            } else {
                Bound::Open(x.clone())
            }
        };
        let lo = self
            .lo
            .as_ref()
            .map_or(Bound::NegInf, |x| bound(x, self.lo_closed));
        let hi = self
            .hi
            .as_ref()
            .map_or(Bound::PosInf, |x| bound(x, self.hi_closed));
        Part::new(lo, hi, self.holes.clone())
    }

    fn contains(&self, x: &BigRational) -> bool {
        self.lo
            .as_ref()
            .is_none_or(|lo| lo < x || (lo == x && self.lo_closed))
            && self
                .hi
                .as_ref()
                .is_none_or(|hi| hi > x || (hi == x && self.hi_closed))
            && !self.holes.contains(x)
    }

    fn landmarks(&self) -> impl Iterator<Item = &BigRational> {
        self.lo.iter().chain(self.hi.iter()).chain(&self.holes)
    }
}

fn rational() -> impl Strategy<Value = BigRational> {
    (-8i64..=8, 1i64..=5).prop_map(|(n, d)| q(n, d))
}

fn interval() -> impl Strategy<Value = Interval> {
    (
        prop::option::of(rational()),
        prop::option::of(rational()),
        any::<bool>(),
        any::<bool>(),
        prop::collection::vec(rational(), 0..5),
    )
        .prop_map(|(lo, hi, lo_closed, hi_closed, holes)| Interval {
            lo,
            hi,
            lo_closed,
            hi_closed,
            holes,
        })
}

#[test]
fn parity_witness_advances_past_excluded_members_of_the_requested_parity() {
    let set = integer_points(
        Bound::Closed(q(-4, 1)),
        Bound::Closed(q(1, 1)),
        [q(-4, 1), q(-2, 1)],
    )
    .unwrap();
    assert_eq!(set.parity_witness(Parity::Even).unwrap(), Some(q(0, 1)));
    let no_even = integer_points(
        Bound::Closed(q(-3, 1)),
        Bound::Closed(q(1, 1)),
        [q(-2, 1), q(0, 1)],
    )
    .unwrap();
    assert!(no_even.parity_witness(Parity::Even).unwrap().is_none());
}

fn normalized(s: &RealSet) -> bool {
    s.parts()
        .windows(2)
        .all(|pair| pair[0].upper().compare_coordinate(pair[1].lower()) == Less)
        && s.parts().iter().all(|p| {
            p.holes().windows(2).all(|w| w[0] < w[1])
                && p.holes().iter().all(|h| {
                    p.lower().compare_point(h) == Less && p.upper().compare_point(h) == Greater
                })
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn union_and_meet_match_exact_membership_on_each_cell(
        a in prop::collection::vec(interval(), 0..6),
        b in prop::collection::vec(interval(), 0..6),
    ) {
        let lhs = RealSet::new(a.iter().filter_map(Interval::part));
        let rhs = RealSet::new(b.iter().filter_map(Interval::part));
        let meet = lhs.as_ref().zip(rhs.as_ref()).and_then(|(a,b)| a.meet(b));
        prop_assert_eq!(&meet, &rhs.as_ref().zip(lhs.as_ref()).and_then(|(b,a)| b.meet(a)));
        prop_assert_eq!(&lhs, &RealSet::new(a.iter().rev().filter_map(Interval::part)));
        prop_assert!(lhs.iter().chain(rhs.iter()).chain(meet.iter()).all(normalized));

        // Membership is constant on each open cell delimited by the input
        // endpoints and holes. Test every boundary and one exact midpoint.
        let mut edges: Vec<_> = a.iter().chain(&b).flat_map(Interval::landmarks).cloned().collect();
        edges.extend([q(-9,1), q(9,1)]);
        edges.sort_unstable();
        edges.dedup();
        let interiors = edges.windows(2).map(|p| (&p[0]+&p[1])*q(1,2));
        let mut nonempty = false;
        for x in edges.iter().cloned().chain(interiors) {
            let in_a = a.iter().any(|p| p.contains(&x));
            let in_b = b.iter().any(|p| p.contains(&x));
            prop_assert_eq!(lhs.as_ref().is_some_and(|r| r.contains(&x)), in_a, "point {}", x);
            prop_assert_eq!(rhs.as_ref().is_some_and(|r| r.contains(&x)), in_b, "point {}", x);
            prop_assert_eq!(meet.as_ref().is_some_and(|r| r.contains(&x)), in_a && in_b, "point {}", x);
            nonempty |= in_a && in_b;
        }
        prop_assert_eq!(meet.is_some(), nonempty);
    }

    #[test]
    fn a_rational_witness_satisfies_the_original_union(parts in prop::collection::vec(interval(), 1..8)) {
        if let Some(set) = RealSet::new(parts.iter().filter_map(Interval::part)) {
            let point = set.rational_witness().unwrap();
            prop_assert!(parts.iter().any(|part| part.contains(&point)), "witness {}", point);
            // An interior witness is dyadic. A closed singleton need not be.
            if parts.iter().any(|p| p.lo.as_ref().zip(p.hi.as_ref()).is_none_or(|(l, h)| l < h)) {
                let d = point.denom();
                prop_assert_eq!(d & (d - BigInt::from(1)), BigInt::from(0));
            }
        }
    }

    #[test]
    fn lattice_witness_matches_exact_parity_existence_after_meet(
        a in prop::collection::vec(interval(), 1..5),
        b in prop::collection::vec(interval(), 1..5),
    ) {
        let project = |source: &[Interval]| RealSet::new(source.iter().filter_map(Interval::part)).and_then(|s| s.integer_points());
        let both = project(&a).zip(project(&b)).and_then(|(l, r)| l.meet(&r));
        let in_both = |q: &BigRational| a.iter().any(|p| p.contains(q)) && b.iter().any(|p| p.contains(q));
        for (parity, odd) in [(Parity::Even, 0), (Parity::Odd, 1)] {
            let witness = both.as_ref().and_then(|set| set.parity_witness(parity).unwrap());
            // Generated finite endpoints and holes are within [-8, 8];
            // a tail witness for either parity is reached by ±10.
            let exists = (-10_i64..=10).any(|n| n.rem_euclid(2) == odd && in_both(&q(n, 1)));
            prop_assert_eq!(witness.is_some(), exists);
            if let Some(x) = witness {
                prop_assert!(x.is_integer() && in_both(&x));
                let n: i64 = x.to_integer().try_into().unwrap();
                prop_assert_eq!(n.rem_euclid(2), odd);
            }
        }
    }

    #[test]
    fn integer_projection_and_meet_match_membership_on_the_lattice(
        a in prop::collection::vec(interval(), 0..6),
        b in prop::collection::vec(interval(), 0..6),
    ) {
        let lhs = RealSet::new(a.iter().filter_map(Interval::part));
        let rhs = RealSet::new(b.iter().filter_map(Interval::part));
        let integers_a = lhs.as_ref().and_then(RealSet::integer_points);
        let integers_b = rhs.as_ref().and_then(RealSet::integer_points);
        let meet = integers_a.as_ref().zip(integers_b.as_ref()).and_then(|(a,b)| a.meet(b));
        let in_a = |x: &BigRational| a.iter().any(|p| p.contains(x));
        let in_b = |x: &BigRational| b.iter().any(|p| p.contains(x));
        if let Some(result) = meet.as_ref() {
            let x = result.witness();
            prop_assert!(x.is_integer() && in_a(&x) && in_b(&x), "witness {}", x);
        }
        let mut nonempty = [false; 3];
        // All finite landmarks lie in [-8, 8]. Include one point in each
        // unbounded tail, so every possible nonempty result has a witness.
        for n in -9..=9 {
            let x = q(n, 1);
            let in_a = in_a(&x);
            let in_b = in_b(&x);
            for (i, (set, expected)) in [(&integers_a, in_a), (&integers_b, in_b), (&meet, in_a && in_b)].into_iter().enumerate() {
                nonempty[i] |= expected;
                prop_assert_eq!(set.as_ref().is_some_and(|s| s.contains(&x)), expected, "integer {}", x);
            }
        }
        prop_assert_eq!([integers_a.is_some(), integers_b.is_some(), meet.is_some()], nonempty);
        prop_assert_eq!(meet, lhs.zip(rhs).and_then(|(a,b)| a.meet(&b)).and_then(|r| r.integer_points()));
    }

    #[test]
    fn lowering_shape_caps_never_excludes_a_member(
        a in prop::collection::vec(interval(), 1..8),
        parts in 0_u32..5,
        holes in 0_u32..5,
    ) {
        if let Some(set) = RealSet::new(a.iter().filter_map(Interval::part)) {
            let capped = set.cap_shape(Some(parts), Some(holes)).unwrap();
            let mut edges: Vec<_> = a.iter().flat_map(Interval::landmarks).cloned().collect();
            edges.extend([q(-9,1), q(9,1)]);
            edges.sort_unstable();
            edges.dedup();
            let interiors = edges.windows(2).map(|p| (&p[0]+&p[1])*q(1,2));
            for x in edges.iter().cloned().chain(interiors) {
                let belongs = a.iter().any(|p| p.contains(&x));
                match &capped {
                    CappedRealSet::Exact(exact) => prop_assert_eq!(exact.contains(&x), belongs),
                    CappedRealSet::Hull { hull, original } => {
                        prop_assert_eq!(original.contains(&x), belongs);
                        prop_assert!(!belongs || hull.contains(&x), "lost member {}", x);
                    }
                }
            }
        }
    }
}

#[test]
fn shape_caps_count_holes_across_parts_and_preserve_the_exact_constraint() {
    let left = Part::new(Bound::Open(q(-2, 1)), Bound::Closed(q(0, 1)), [q(-1, 1)]).unwrap();
    let right = Part::new(Bound::Closed(q(2, 1)), Bound::Open(q(4, 1)), [q(3, 1)]).unwrap();
    let set = RealSet::new([left, right]).unwrap();
    assert!(matches!(
        set.cap_shape(Some(2), Some(2)).unwrap(),
        CappedRealSet::Exact(_)
    ));
    for (parts, holes) in [(Some(1), None), (None, Some(1))] {
        let CappedRealSet::Hull { hull, original } = set.cap_shape(parts, holes).unwrap() else {
            panic!("budget exceeded without a fallback");
        };
        assert_eq!(hull.lower(), &Bound::Open(q(-2, 1)));
        assert_eq!(hull.upper(), &Bound::Open(q(4, 1)));
        for removed in [q(-1, 1), q(1, 1), q(3, 1)] {
            assert!(hull.contains(&removed));
            assert!(!original.contains(&removed));
        }
    }
}

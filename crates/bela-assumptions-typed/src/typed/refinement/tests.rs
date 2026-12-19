use super::*;
use proptest::prelude::*;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

fn range(lo: BigRational, hi: BigRational, holes: Vec<BigRational>) -> RealSet {
    RealSet::new(Part::new(Bound::Closed(lo), Bound::Closed(hi), holes)).unwrap()
}

#[test]
fn a_dense_refinement_can_become_empty_in_a_smaller_sort() {
    let fractional =
        OrderedRefinement::from_constraint(OrderedSort::Real, range(q(1, 5), q(4, 5), vec![]))
            .unwrap();
    assert!(fractional.contains_rational(&q(1, 2)));
    assert_eq!(
        fractional.meet(&OrderedRefinement::unrestricted(OrderedSort::Int)),
        Err(EmptyRefinement)
    );
    let negative_integer =
        OrderedRefinement::from_constraint(OrderedSort::Int, range(q(-2, 1), q(-1, 1), vec![]))
            .unwrap();
    assert_eq!(
        negative_integer.meet(&OrderedRefinement::unrestricted(OrderedSort::Nat)),
        Err(EmptyRefinement)
    );
}

#[test]
fn zero_is_excluded_by_a_hole_and_not_by_the_natural_sort() {
    let set = range(q(-1, 1), q(1, 1), vec![q(0, 1)]);
    let nat = OrderedRefinement::unrestricted(OrderedSort::Nat);
    assert!(nat.contains_rational(&q(0, 1)));
    let cut = OrderedRefinement::from_constraint(OrderedSort::Rat, set).unwrap();
    assert_eq!(
        cut.possible_signs(),
        PossibleSigns {
            negative: true,
            zero: false,
            positive: true
        }
    );
    assert_eq!(
        nat.meet(&cut).unwrap().possible_signs(),
        PossibleSigns {
            negative: false,
            zero: false,
            positive: true
        }
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn a_lattice_meet_keeps_exactly_the_admissible_points(
        lower in -7i64..7,
        width in 1i64..=7,
        holes in prop::collection::vec(-8i64..=8, 0..6),
        natural in any::<bool>(),
    ) {
        let upper = lower + width;
        let sort = if natural { OrderedSort::Nat } else { OrderedSort::Int };
        let dense = OrderedRefinement::from_constraint(OrderedSort::Real,
            range(q(lower, 2), q(upper, 2), holes.iter().map(|n| q(*n, 2)).collect()),
        ).unwrap();
        let lattice = OrderedRefinement::unrestricted(sort);
        let meet = lattice.meet(&dense);
        prop_assert_eq!(&meet, &dense.meet(&lattice));
        let mut expected_signs = PossibleSigns { negative: false, zero: false, positive: false };
        for n in -8..=8 {
            let allowed = (!natural || n >= 0) && (lower..=upper).contains(&(2*n)) && !holes.contains(&(2*n));
            prop_assert_eq!(meet.as_ref().is_ok_and(|r| r.contains_rational(&q(n, 1))), allowed);
            prop_assert!(!meet.as_ref().is_ok_and(|r| r.contains_rational(&q(2*n+1, 2))));
            expected_signs.negative |= allowed && n < 0;
            expected_signs.zero |= allowed && n == 0;
            expected_signs.positive |= allowed && n > 0;
        }
        prop_assert_eq!(meet.is_ok(), expected_signs.negative || expected_signs.zero || expected_signs.positive);
        if let Ok(set) = meet {
            prop_assert_eq!(set.possible_signs(), expected_signs);
            prop_assert_eq!(set.sort(), sort);
        }
    }
}

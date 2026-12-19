use super::*;
use crate::typed::{Bound, ExactPart};
use num_rational::BigRational as Q;

fn integer(n: i64) -> ExactReal {
    ExactReal::rational(Q::from_integer(n.into()))
}

fn pi_shift(n: i64) -> ExactReal {
    integer(n).shift_pi(Q::from_integer(1.into()))
}

fn interval(lo: ExactReal, hi: ExactReal) -> ExactRealSet {
    let part = ExactPart::new(Bound::Closed(lo), Bound::Closed(hi), [], Some(64))
        .unwrap()
        .unwrap();
    ExactRealSet::new([part], Some(64)).unwrap().unwrap()
}

#[test]
fn an_undecided_comparison_defers_only_the_constraint_and_cannot_hide_a_contradiction() {
    let initial = interval(integer(-10), integer(10));
    let requires_pi = interval(integer(0), pi_shift(0));
    let bounds = [
        ExactBoundConstraint::General,
        ExactBoundConstraint::Set(&requires_pi),
    ];
    let outcome = initial
        .clone()
        .assess_projected_bounds(&bounds, Some(0))
        .unwrap();
    let ExactBoundAssessment::Unverified {
        refinement,
        reason: ExactBoundDeferral::Constraints(pending),
    } = outcome
    else {
        panic!("expected unsupported predicates to stay unverified");
    };
    assert_eq!(pending, [0, 1]);
    assert!(refinement.contains(&integer(5), Some(0)).unwrap());
    let impossible = interval(integer(11), integer(12));
    let outcome = initial
        .assess_projected_bounds(
            &[bounds[0], bounds[1], ExactBoundConstraint::Set(&impossible)],
            Some(0),
        )
        .unwrap();
    assert!(matches!(outcome, ExactBoundAssessment::Refuted { core } if core == [2]));
}

#[test]
fn undecided_witness_is_not_empty_and_can_be_rechecked_at_higher_precision() {
    let initial = interval(pi_shift(0), pi_shift(1));
    let outcome = initial
        .clone()
        .assess_projected_bounds(&[], Some(0))
        .unwrap();
    assert!(matches!(
        outcome,
        ExactBoundAssessment::Unverified {
            reason: ExactBoundDeferral::WitnessPrecision,
            ..
        }
    ));
    let outcome = initial.assess_projected_bounds(&[], Some(64)).unwrap();
    let ExactBoundAssessment::Witnessed {
        refinement,
        witness,
    } = outcome
    else {
        panic!("expected a certified witness")
    };
    assert!(refinement.contains(&witness, Some(64)).unwrap());
    let q = witness.as_rational().unwrap();
    assert!(&Q::from_integer(3.into()) < q && q < &Q::from_integer(5.into()));
}

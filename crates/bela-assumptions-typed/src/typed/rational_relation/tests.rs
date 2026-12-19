use super::*;
use num_rational::BigRational;
use proptest::prelude::*;
use bela_core::{assume::Fact, expr::Context};

#[test]
fn unsupported_relations_are_not_treated_as_empty_or_unconstrained() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let y = c.symbol_with("y", &[(Fact::Real, true)]).unwrap();
    for rhs in [y, c.sqrt(&c.int(2)).unwrap()] {
        let comparison = c.relational(Compound::StrictLessThan, &x, &rhs).unwrap();
        assert!(RealSet::from_rational_relation(&x, &comparison).is_none());
    }
}

fn box_refinement() -> RealSet {
    let lo = BigRational::from_integer((-4).into());
    let hi = BigRational::from_integer(4.into());
    RealSet::new([Part::new(Bound::Closed(lo), Bound::Closed(hi), []).unwrap()]).unwrap()
}

#[test]
fn an_unsupported_constraint_keeps_admission_unverified_but_cannot_hide_a_refutation() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let y = c.symbol_with("y", &[(Fact::Real, true)]).unwrap();
    let cross_variable = c.relational(Compound::StrictLessThan, &x, &y).unwrap();
    let lower = c
        .relational(Compound::StrictGreaterThan, &x, &c.int(1))
        .unwrap();
    let bounds = [cross_variable, lower];
    let verdict = box_refinement()
        .assess_rational_bounds(&x, &bounds)
        .unwrap();
    let RationalBoundAssessment::Unverified {
        refinement,
        pending,
    } = verdict
    else {
        panic!("cannot certify the second variable");
    };
    assert_eq!(pending, [0]);
    assert!(!refinement.contains(&BigRational::from_integer(1.into())));
    assert!(refinement.contains(&BigRational::from_integer(2.into())));
    let impossible = c.relational(Compound::LessThan, &x, &c.int(1)).unwrap();
    let [first, second] = bounds;
    let verdict = box_refinement()
        .assess_rational_bounds(&x, &[first, second, impossible])
        .unwrap();
    assert!(matches!(verdict, RationalBoundAssessment::Refuted { core } if core == [1, 2]));
}

proptest! {
    #[test]
    fn assessed_conjunctions_supply_an_exact_witness_or_a_contradictory_core(
        bounds in prop::collection::vec((0usize..6, -4_i32..=4, 1_i32..=5), 0..8),
    ) {
        let c = Context::new();
        let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
        let relation = [Compound::Equality, Compound::Unequality, Compound::StrictLessThan,
                         Compound::LessThan, Compound::StrictGreaterThan, Compound::GreaterThan];
        let mut critical = vec![BigRational::from_integer((-4).into()), BigRational::from_integer(4.into())];
        let predicates: Vec<_> = bounds.into_iter().map(|(op, n, d)| {
            let q = BigRational::new(n.into(), d.into());
            critical.push(q.clone());
            c.relational(relation[op], &x, &c.number_rat(q)).unwrap()
        }).collect();
        critical.sort_unstable();
        critical.dedup();
        let midpoints = critical.windows(2).map(|w| (&w[0] + &w[1])/BigRational::from_integer(2.into()));
        let initial = box_refinement();
        let holds = |q: &BigRational, p: &Expr| c.subs(p, &x, &c.number_rat(q.clone())).unwrap() == c.boolean(true);
        match initial.clone().assess_rational_bounds(&x, &predicates).unwrap() {
            RationalBoundAssessment::Witnessed { witness, refinement } => {
                prop_assert!(initial.contains(&witness) && refinement.contains(&witness));
                prop_assert!(predicates.iter().all(|p| holds(&witness, p)));
            }
            RationalBoundAssessment::Refuted { core } => {
                // The truth of a rational comparison is constant between
                // consecutive endpoints, so endpoints and midpoints suffice.
                for q in critical.iter().cloned().chain(midpoints) {
                    prop_assert!(core.iter().any(|i| !holds(&q, &predicates[*i])));
                }
            }
            RationalBoundAssessment::Unverified { .. } => prop_assert!(false, "only rational comparisons were supplied"),
        }
    }

    #[test]
    fn admitted_bound_has_the_same_truth_after_exact_specialization(
        n in -10_i64..=10,
        d in 1_i64..=9,
        reverse in any::<bool>(),
    ) {
        let c = Context::new();
        let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
        let bound = BigRational::new(n.into(), d.into());
        let rhs = c.number_rat(bound.clone());
        let (lhs, rhs) = if reverse { (&rhs, &x) } else { (&x, &rhs) };
        for relation in [Compound::Equality, Compound::Unequality, Compound::StrictLessThan,
                         Compound::LessThan, Compound::StrictGreaterThan, Compound::GreaterThan] {
            let predicate = c.relational(relation, lhs, rhs).unwrap();
            let set = RealSet::from_rational_relation(&x, &predicate).unwrap();
            for offset in [-1, 0, 1] {
                let point = &bound + BigRational::new(offset.into(), 11.into());
                let evaluated = c.subs(&predicate, &x, &c.number_rat(point.clone())).unwrap();
                prop_assert_eq!(evaluated, c.boolean(set.contains(&point)));
            }
        }
    }
}

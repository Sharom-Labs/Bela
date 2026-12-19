use bela_core::Context;

use super::{Claim, Detail, Evidence, Level};

#[test]
fn reconstructing_a_factorization_does_not_claim_irreducibility() {
    let c = Context::new();
    let x = c.symbol("x");
    let input = c.add([c.pow(&x, &c.int(2)).unwrap(), c.int(-1)]).unwrap();
    let product = c
        .mul([
            c.add([x.clone(), c.one()]).unwrap(),
            c.add([x, c.int(-1)]).unwrap(),
        ])
        .unwrap();
    let evidence = Evidence::check(Claim::FactorReconstruction, &input, &product);
    assert_eq!(evidence.level, Level::Proved);
    assert_eq!(evidence.is_complete, None);
    assert!(evidence.scope.contains("not irreducibility"));
}

#[test]
fn an_incorrect_report_result_fails_the_minimum_evidence_policy() {
    let c = Context::new();
    let x = c.symbol("x");
    let result = c.add([x.clone(), c.one()]).unwrap();
    let evidence = Evidence::check(Claim::Simplification, &x, &result);
    assert_eq!(evidence.level, Level::Failed);
    assert!(!evidence.level.meets(Level::Unsupported));
    assert!(matches!(evidence.detail, Detail::Counterexample(_)));
    assert!(evidence.certificate.is_none());
}

#[test]
fn matching_finite_samples_are_diagnostics_never_certificates() {
    use std::time::Duration;
    use bela_result_checkers::{Point, PointPredicate, Verdict};

    let c = Context::new();
    let evidence = Evidence::from_verdict(
        "equivalence of input and result",
        Verdict::CertifiedAtPoints {
            seed: 1,
            predicate: PointPredicate::ExactEquality,
            points: vec![Point {
                substitutions: vec![(c.symbol("x"), c.one())],
                left: c.one(),
                right: c.one(),
                bits: None,
                bounds: None,
            }],
        },
        Duration::ZERO,
    );
    assert_eq!(evidence.level, Level::Inconclusive);
    assert!(matches!(evidence.detail, Detail::Samples { .. }));
    assert!(evidence.certificate.is_none());
    assert!(!evidence.level.meets(Level::Checked));
}

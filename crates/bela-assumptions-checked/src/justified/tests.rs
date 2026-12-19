use super::*;
use bela_core::{assume::Fact, predicate::Pred};

fn proved(result: Justified) -> Justification {
    let Justified::Proved {
        answer: true,
        justification,
    } = result
    else {
        panic!("expected a positive proof, got {result:?}");
    };
    assert!(justification.replay());
    justification
}

#[test]
fn declared_sign_proves_nonzero_with_an_exact_minimal_core() {
    let ctx = Context::new();
    let x = ctx.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let local = ctx.q(Pred::Complex, std::slice::from_ref(&x));
    let query = ctx.q(Pred::NonZero, std::slice::from_ref(&x));
    let mut evidence = proved(ask_justified(&ctx, &query, &local, &[], &[]).unwrap());
    let &[id] = evidence.core() else {
        panic!("the sign alone suffices")
    };
    assert!(evidence.minimal());
    assert_eq!(
        evidence.premises()[id].origin,
        Origin::Declared {
            symbol: x,
            predicate: "positive"
        }
    );
    evidence.premises.remove(id);
    assert!(!evidence.replay());
}

#[test]
fn resolution_record_roundtrips_without_reparsing_the_query() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let positive = ctx.q(Pred::Positive, &[x.clone()]);
    let nonzero = ctx.q(Pred::NonZero, &[x.clone()]);
    let real = ctx.q(Pred::Real, &[x]);
    let evidence = proved(ask_justified(&ctx, &nonzero, &positive, &[], &[]).unwrap());
    assert!(evidence.minimal());
    let record: serde_json::Value = serde_json::from_str(&evidence.to_json().to_string()).unwrap();
    let replayed = Justification::from_json(&nonzero, &positive, &[], &record).unwrap();
    assert!(replayed.replay());
    assert_eq!(replayed.to_string(), evidence.to_string());
    assert!(Justification::from_json(&real, &positive, &[], &record).is_none());
    assert!(Justification::from_json(&nonzero, &ctx.boolean(true), &[], &record).is_none());

    use serde_json::json;
    let pivot = record["proof"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .position(|step| step.get("pivot").is_some())
        .unwrap();
    for (path, value) in [
        ("/answer", json!(false)),
        ("/status", json!("inconsistent")),
        ("/witness", json!(null)),
        ("/core", json!([])),
        ("/proof/end", json!(0)),
        ("/proof/deletions", json!([])),
        ("/rules/0/id", json!("facts.Forged")),
        (&format!("/proof/steps/{pivot}/pivot/property"), json!(255)),
    ] {
        let mut forged = record.clone();
        *forged.pointer_mut(path).unwrap() = value;
        assert!(
            Justification::from_json(&nonzero, &positive, &[], &forged).is_none(),
            "{path}"
        );
    }
}

#[test]
fn disjunctive_local_assumption_and_scoped_exclusion_both_matter() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let positive = ctx.q(Pred::Positive, std::slice::from_ref(&x));
    let negative = ctx.q(Pred::Negative, std::slice::from_ref(&x));
    let disjunction = ctx
        .and_or(false, vec![positive.clone(), negative.clone()])
        .unwrap();
    let exclude = ctx.not(&negative).unwrap();
    let evidence = proved(
        ask_justified(
            &ctx,
            &positive,
            &disjunction,
            std::slice::from_ref(&exclude),
            &[],
        )
        .unwrap(),
    );
    assert_eq!(evidence.core().len(), 2);
    assert!(evidence.minimal());
    assert!(matches!(&evidence.premises()[0].origin, Origin::Local));
    assert!(matches!(
        &evidence.premises()[1].origin,
        Origin::Scope { index: 0 }
    ));
    for (local, scoped) in [(&disjunction, vec![]), (&ctx.boolean(true), vec![exclude])] {
        assert!(matches!(
            ask_justified(&ctx, &positive, local, &scoped, &[]).unwrap(),
            Justified::Unjustified { .. }
        ));
    }
}

#[test]
fn sign_proof_cores_remain_sufficient_and_each_member_is_necessary() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let ys = ctx.q(Pred::Positive, &[y]);
    let yes = ctx.boolean(true);
    let predicates = [
        Pred::Positive,
        Pred::Negative,
        Pred::Zero,
        Pred::NonZero,
        Pred::Real,
    ];
    let mut minimal_proofs = 0;
    for source in predicates {
        let fact = ctx.q(source, &[x.clone()]);
        let premises = ctx.and_or(true, vec![fact, ys.clone()]).unwrap();
        for target in predicates {
            let query = ctx.q(target, &[x.clone()]);
            let Justified::Proved {
                answer,
                justification,
            } = ask_justified(&ctx, &query, &premises, &[], &[]).unwrap()
            else {
                continue;
            };
            let core: Vec<_> = justification
                .core()
                .iter()
                .map(|&id| justification.premises()[id].fact.clone())
                .collect();
            assert!(
                matches!(ask_justified(&ctx, &query, &yes, &core, &[]).unwrap(),
                Justified::Proved { answer: got, .. } if got == answer)
            );
            if !justification.minimal() {
                continue;
            }
            minimal_proofs += 1;
            for i in 0..core.len() {
                let mut reduced = core.clone();
                reduced.remove(i);
                assert!(matches!(
                    ask_justified(&ctx, &query, &yes, &reduced, &[]).unwrap(),
                    Justified::Unjustified { .. }
                ));
            }
        }
    }
    assert!(minimal_proofs > 0);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(16))]
    #[test]
    fn minimized_scoped_cores_reprove_the_query(positive: bool, extra_facts in 0u8..16) {
        let ctx = Context::new();
        let x = ctx.symbol("x");
        let pos = ctx.q(Pred::Positive, &[x.clone()]);
        let neg = ctx.q(Pred::Negative, &[x]);
        let local = ctx.and_or(false, vec![pos.clone(), neg.clone()]).unwrap();
        let (query, other) = if positive { (pos, neg) } else { (neg, pos) };
        let mut scope = vec![ctx.not(&other).unwrap()];
        // Keep the generated cases inside the admitted three-symbol fragment.
        for (i, pred) in [Pred::Real, Pred::Complex, Pred::Real, Pred::Complex].into_iter().enumerate() {
            if extra_facts & (1 << i) != 0 {
                scope.push(ctx.q(pred, &[ctx.symbol(&format!("z{}", i / 2))]));
            }
        }
        let result = proved(ask_justified(&ctx, &query, &local, &scope, &[]).unwrap());
        proptest::prop_assert!(result.minimal());
        let core: Vec<_> = result.core().iter().map(|&id| result.premises()[id].fact.clone()).collect();
        let yes = ctx.boolean(true);
        proved(ask_justified(&ctx, &query, &yes, &core, &[]).unwrap());
        for i in 0..core.len() {
            let mut reduced = core.clone();
            reduced.remove(i);
            let result = ask_justified(&ctx, &query, &yes, &reduced, &[]).unwrap();
            proptest::prop_assert!(matches!(result, Justified::Unjustified { .. }), "{result:?}");
        }
    }
}

#[test]
fn large_boolean_distribution_declines_instead_of_building_a_proof() {
    let ctx = Context::new();
    let alternatives = (0..8)
        .map(|i| {
            let x = ctx.symbol(&format!("x{i}"));
            ctx.and_or(
                true,
                vec![
                    ctx.q(Pred::Positive, &[x.clone()]),
                    ctx.q(Pred::Negative, &[x]),
                ],
            )
            .unwrap()
        })
        .collect();
    let assumptions = ctx.and_or(false, alternatives).unwrap();
    let query = ctx.q(Pred::Real, &[ctx.symbol("x0")]);
    assert!(matches!(
        ask_justified(&ctx, &query, &assumptions, &[], &[]).unwrap(),
        Justified::Unjustified {
            reason: Reason::Budget,
            ..
        }
    ));
}

#[test]
fn inconsistent_sign_assumptions_do_not_prove_a_query() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let sign = |p| ctx.q(p, std::slice::from_ref(&x));
    let result = ask_justified(
        &ctx,
        &sign(Pred::Zero),
        &sign(Pred::Positive),
        &[sign(Pred::Negative)],
        &[],
    )
    .unwrap();
    let Justified::Inconsistent { justification } = result else {
        panic!("expected a contradiction: {result:?}");
    };
    assert_eq!(justification.answer(), None);
    assert_eq!(justification.core().len(), 2);
    assert!(justification.replay());
}

use super::*;
use crate::justified::{Justified, ask_justified};
use bela_core::Context;

fn real(ctx: &Context, name: &str) -> Expr {
    ctx.symbol_with(name, &[(Fact::Real, true)]).unwrap()
}

fn relation(ctx: &Context, op: Compound, a: &Expr, b: &Expr) -> Expr {
    ctx.relational(op, a, b).unwrap()
}

#[test]
fn strict_affine_implication_replays_and_rejects_corruption() {
    crate::test_support::install_subsystems();
    use Compound::{GreaterThan, StrictGreaterThan};
    let ctx = Context::new();
    let x = real(&ctx, "x");
    let y = real(&ctx, "y");
    let p = relation(&ctx, StrictGreaterThan, &x, &ctx.one());
    let q = relation(&ctx, GreaterThan, &y, &ctx.int(2));
    let goal = relation(&ctx, StrictGreaterThan, &(&x + &y), &ctx.int(3));
    let redundant = relation(&ctx, GreaterThan, &x, &ctx.zero());
    let Justified::Proved {
        answer: true,
        mut justification,
    } = ask_justified(&ctx, &goal, &p, &[q, redundant], &[]).unwrap()
    else {
        panic!("expected a strict affine proof")
    };
    assert!(justification.replay());
    assert_eq!(justification.core(), [0, 1]);
    assert!(justification.minimal());
    let Evidence::Farkas(ref mut proof) = justification.proof else {
        panic!("expected Farkas evidence")
    };
    proof.branches[0].strict ^= true;
    assert!(!justification.replay());
    let Evidence::Farkas(ref mut proof) = justification.proof else {
        unreachable!()
    };
    proof.branches[0].strict ^= true;
    proof.branches[0].sum[0].1 += rational(1);
    assert!(!justification.replay());
}

#[test]
fn bounded_disjunction_proves_each_branch_and_keeps_a_feasibility_witness() {
    let ctx = Context::new();
    let x = real(&ctx, "x");
    let ge = |n| relation(&ctx, Compound::GreaterThan, &x, &ctx.int(n));
    let split = ctx.and_or(false, vec![ge(2), ge(5)]).unwrap();
    let query = ge(1);
    let result = ask_justified(&ctx, &query, &split, &[], &[]).unwrap();
    let Justified::Proved {
        answer: true,
        justification,
    } = result
    else {
        panic!("{result:?}")
    };
    assert!(justification.replay());
    assert!(justification.minimal());
    assert_eq!(justification.core(), [0]);
    let record = justification.to_json();
    assert!(Justification::from_json(&query, &split, &[], &record).is_some());
    for (field, value) in [
        ("coeff", serde_json::json!("17/13")),
        ("row", serde_json::json!(99999)),
    ] {
        let mut forged = record.clone();
        forged["proof"]["branches"][0]["weights"][0][field] = value;
        assert!(Justification::from_json(&query, &split, &[], &forged).is_none());
    }
    let mut missing_branch = record.clone();
    missing_branch["proof"]["branches"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(Justification::from_json(&query, &split, &[], &missing_branch).is_none());
    let mut forged = record;
    let branch = &mut forged["proof"]["branches"][0];
    branch["strict"] = serde_json::json!(!branch["strict"].as_bool().unwrap());
    assert!(Justification::from_json(&query, &split, &[], &forged).is_none());
}

#[test]
fn reasking_with_the_core_works_and_each_deleted_bound_has_a_countermodel() {
    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let x = real(&ctx, "x");
    let y = real(&ctx, "y");
    for (a, b) in [(-5, 9), (-3, -2), (0, 4), (1, 2), (6, -4)] {
        let bound =
            |symbol: &Expr, floor| relation(&ctx, Compound::GreaterThan, symbol, &ctx.int(floor));
        let query = bound(&(&x + &y), a + b);
        let hypotheses = [bound(&x, a), bound(&y, b), bound(&x, a - 1)];
        let question =
            |facts: &[Expr]| ask_justified(&ctx, &query, &ctx.boolean(true), facts, &[]).unwrap();
        let Justified::Proved { justification, .. } = question(&hypotheses) else {
            panic!("{a}, {b}")
        };
        let used: Vec<_> = justification
            .core()
            .iter()
            .map(|&id| justification.premises()[id].fact.clone())
            .collect();
        assert!(justification.minimal());
        assert!(matches!(
            question(&used),
            Justified::Proved { answer: true, .. }
        ));
        for removed in 0..used.len() {
            let mut weaker = used.clone();
            weaker.remove(removed);
            assert!(!matches!(
                question(&weaker),
                Justified::Proved { answer: true, .. }
            ));
        }
    }
}

#[test]
fn contradictory_affine_premises_have_no_query_answer() {
    let ctx = Context::new();
    let x = real(&ctx, "x");
    let lo = relation(&ctx, Compound::StrictGreaterThan, &x, &ctx.one());
    let hi = relation(&ctx, Compound::LessThan, &x, &ctx.one());
    let unrelated = relation(&ctx, Compound::GreaterThan, &x, &ctx.int(-10));
    let result = ask_justified(&ctx, &unrelated, &lo, &[hi], &[]).unwrap();
    let Justified::Inconsistent { justification } = result else {
        panic!("{result:?}")
    };
    assert!(justification.replay());
    assert_eq!(justification.answer(), None);
    assert!(justification.minimal());
}

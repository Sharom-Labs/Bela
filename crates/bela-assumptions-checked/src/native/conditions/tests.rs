use super::*;
use bela_core::{Context, assume::Fact};

#[test]
fn checked_conditions_are_minimal_and_not_vacuous() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let lt = |a: &Expr, b: &Expr| {
        c.logic_unevaluated(Compound::StrictLessThan, vec![a.clone(), b.clone()])
            .unwrap()
    };
    let pos = lt(&c.zero(), &x);
    let above = lt(&c.one(), &x);
    let both = c
        .logic_unevaluated(Compound::And, vec![pos.clone(), above.clone()])
        .unwrap();
    let Answer::Conditional(mut evidence) = ask_with_conditions(&both, &[]) else {
        panic!("conditional")
    };
    assert_eq!(evidence.conditions(), &[above.clone()]);
    assert!(evidence.replay());
    let mut tampered = evidence.clone();
    tampered.conditions[0] = pos.clone();
    assert!(!tampered.replay());
    evidence.necessary.clear();
    assert!(!evidence.replay());
    let log = c.func_unevaluated(Func::Log, &[x.clone()]).unwrap();
    let q = lt(&c.zero(), &log);
    let Answer::Conditional(evidence) = ask_with_conditions(&q, &[]) else {
        panic!("log threshold")
    };
    assert_eq!(evidence.conditions(), &[above]);
    assert!(evidence.replay());
    let neg = lt(&x, &c.zero());
    let Answer::Proved(p) = ask_with_conditions(&pos, &[neg.clone()]) else {
        panic!("false proof")
    };
    assert_eq!(p.replay(), Some(false));
    assert!(matches!(
        ask_with_conditions(&q, &[neg, pos]),
        Answer::Unknown
    ));
}

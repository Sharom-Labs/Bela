//! No owner installation in this binary: kernel behavior must be explicit.
use bela_core::rewrite::Target;
use bela_core::{Context, Error, Func, Node, Special};

#[test]
fn missing_rewrite_and_normal_form_owners_are_named() {
    let c = Context::new();
    let x = c.symbol("x");
    let sin = c.intern(Node::Func(Func::Sin, vec![x.clone()].into()));
    assert!(
        matches!(c.rewrite_node(&sin, std::slice::from_ref(&x), Target::Exp),
        Err(Error::Runtime(message)) if message.contains("bela-special"))
    );
    let _ = bela_core::take_pending_error();
    assert!(matches!(
        c.to_nnf(&x),
        Err(Error::Runtime(message)) if message.contains("bela-logic")
    ));
    let _ = bela_core::take_pending_error();
    // Validation still precedes owner dispatch.
    assert!(c.rewrite_node(&sin, &[], Target::Exp).is_err());
    let other = Context::new();
    assert!(c.rewrite(&other.symbol("x"), Target::Exp).is_err());
    assert!(c.to_nnf(&other.symbol("x")).is_err());
    assert!(
        c.rewrite_node(&sin, &[other.symbol("x")], Target::Exp)
            .is_err()
    );
}

#[test]
fn construction_required_rules_and_target_names_stay_in_core() {
    let c = Context::new();
    let x = c.symbol("x");
    let abs = c.intern(Node::Func(Func::Abs, vec![x.clone()].into()));
    let sign = c.func_(Func::Sign, vec![x.clone()]);
    assert_eq!(c.rewrite(&abs, Target::Sign).unwrap(), c.div_(&x, &sign));
    assert_eq!(
        Target::from_name("gamma"),
        Some(Target::Gamma { piecewise: true })
    );
    assert_eq!(Target::from_name("sqrt"), Some(Target::Sqrt));
    assert_eq!(Target::from_name("not_a_rewrite_target"), None);
    let golden = c.special(Special::GoldenRatio);
    assert_ne!(c.rewrite(&golden, Target::Sqrt).unwrap(), golden);
}

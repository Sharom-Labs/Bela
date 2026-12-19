//! Phase-2 hyperexpand service regression sources; run after the combined peel.
use bela_core::ext::hyperexpand::{Rewrite, nonrep, nonrep_guard};
use bela_core::{Context, Func, Node};

mod test_support;

fn context() -> Context {
    test_support::install_subsystems();
    Context::new()
}

#[test]
fn strict_and_full_hyper_services_keep_the_same_elementary_answer() {
    let c = context();
    let x = c.symbol("x");
    let exp = c.func_(Func::Exp, vec![x.clone()]);
    assert_eq!(c.hyperexpand_hyper(&[], &[], &x).unwrap(), exp);
    for rewrite in [
        Rewrite::Off,
        Rewrite::Default,
        Rewrite::NonRep,
        Rewrite::NonRepSmall,
    ] {
        assert_eq!(
            c.hyperexpand_hyper_full(&[], &[], &x, rewrite).unwrap(),
            exp
        );
    }
    let h = c.hyper_new(&[], &[], &x, true).unwrap();
    assert_eq!(c.hyperexpand(&h).unwrap(), exp);
    assert_eq!(c.hyperexpand_(&h), exp);
}

#[test]
fn traversal_expands_hyper_before_meijer_and_retains_support_conditions() {
    let c = context();
    let x = c.symbol("x");
    let h = c.hyper_new(&[], &[], &x, true).unwrap();
    let g = c.meijerg_new(&[], &[], &[c.zero()], &[], &x, true).unwrap();
    let expected = c.add_(vec![
        c.func_(Func::Exp, vec![x.clone()]),
        c.func_(Func::Exp, vec![c.neg_(&x)]),
    ]);
    assert_eq!(c.hyperexpand(&c.add_(vec![h, g])).unwrap(), expected);
    let compact = c
        .meijerg_new(&[], &[c.one()], &[c.zero()], &[], &x, true)
        .unwrap();
    assert!(matches!(
        c.hyperexpand(&compact).unwrap().node(),
        Node::Func(Func::Piecewise, _)
    ));
    let cut = c
        .meijerg_new(&[], &[c.one()], &[c.zero()], &[], &c.int(-1), true)
        .unwrap();
    assert_eq!(c.hyperexpand(&cut).unwrap(), cut);
}

#[test]
fn nonrep_is_the_same_nested_memo_setting_across_the_service_boundary() {
    let c = context();
    let original = nonrep();
    {
        let _outer = nonrep_guard(true);
        assert!(nonrep());
        {
            let _inner = nonrep_guard(false);
            assert!(!nonrep());
            let x = c.symbol("x");
            assert_eq!(
                c.hyperexpand_hyper(&[], &[], &x).unwrap(),
                c.func_(Func::Exp, vec![x])
            );
        }
        assert!(nonrep());
    }
    assert_eq!(nonrep(), original);
}

#[test]
fn checked_entry_keeps_context_validation_and_non_hyper_nodes_unchanged() {
    let c = context();
    let x = c.symbol("x");
    assert_eq!(c.hyperexpand(&x).unwrap(), x);
    assert_eq!(
        c.meijerg_hyperexpand(&x, false, Rewrite::Default, None)
            .unwrap(),
        None
    );
    let other = Context::new();
    let foreign = other.hyper_new(&[], &[], &other.symbol("y"), true).unwrap();
    assert!(c.hyperexpand(&foreign).is_err());
}

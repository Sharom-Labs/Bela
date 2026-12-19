//! Raw heads are structural data; evaluating an owned head requires its owner.
use bela_core::rewrite::Target;
use bela_core::{Context, Error, Func, Node};

fn missing(result: Result<impl std::fmt::Debug, Error>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error, Error::Runtime(ref message) if message.contains("bela-special")),
        "{error:?}"
    );
    let _ = bela_core::take_pending_error();
}

#[test]
fn missing_owner_fails_instead_of_giving_unevaluated_class_results() {
    let c = Context::new();
    let x = c.symbol("x");
    missing(c.func(Func::Gamma, std::slice::from_ref(&x)));
    // Explicitly raw construction is still possible without evaluation.
    let g = c.intern(Node::Func(Func::Gamma, vec![x.clone()].into_boxed_slice()));
    assert!(matches!(g.node(), Node::Func(Func::Gamma, _)));
    missing(c.expand_func(&g, false));
    missing(c.rewrite(&g, Target::Tractable));
    missing(c.function_fdiff(&g, 0));
    let d = c.intern(Node::Func(
        Func::DiracDelta,
        vec![x.clone()].into_boxed_slice(),
    ));
    missing(c.delta_expand_rule(&d, &x));
    // Elementary evaluation and raw hyper data are complete kernel services.
    assert_eq!(c.func_(Func::Sin, vec![c.zero()]), c.zero());
    let h = c
        .hyper_new_flags(&[c.one()], &[c.int(2)], &x, false, false)
        .unwrap();
    let (ap, bq, z) = bela_core::build::hyper_node::hyper_parts(h.args());
    assert_eq!(ap, &[c.one()]);
    assert_eq!(bq, &[c.int(2)]);
    assert_eq!(z, &x);
    assert_eq!(c.func_(Func::KroneckerDelta, vec![x.clone(), x]), c.one());
    assert!(bela_core::take_pending_error().is_none());
}

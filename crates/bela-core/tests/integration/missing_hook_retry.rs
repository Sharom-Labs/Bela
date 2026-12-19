//! Missing provider queries must not be cached as mathematical unknowns.
//! A tiny protocol fixture, not an upward dependency on an owner crate.
use bela_core::assume::{Fact, ask};
use bela_core::ext::codegen_functions::{self, CodegenFunctions};
use bela_core::{Context, Error, Expr, Func, Node};

struct Fixture;
impl CodegenFunctions for Fixture {
    fn fact(&self, _: &Context, _: Func, _: &[Expr], fact: Fact) -> Option<Option<bool>> {
        (fact == Fact::Real).then_some(Some(true))
    }
}

pub(super) fn a_missing_fact_query_can_be_retried_after_registration() {
    let c = Context::new();
    let e = c.intern(Node::Func(Func::Expm1, vec![c.symbol("x")].into()));
    assert_eq!(ask(&e, Fact::Real), None);
    let error = bela_core::take_pending_error().expect("missing owner must be diagnosed");
    assert!(
        matches!(error, Error::Runtime(ref message) if message.contains("bela-codegen")),
        "{error:?}"
    );
    codegen_functions::register(&Fixture);
    assert_eq!(ask(&e, Fact::Real), Some(true));
    assert!(bela_core::take_pending_error().is_none());
}

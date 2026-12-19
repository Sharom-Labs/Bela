//! An isolated binary: no test installs a specialist provider here.
use bela_core::assume::Fact;
use bela_core::{Context, Func};

#[test]
fn absent_provider_does_not_invent_a_fact() {
    let c = Context::new();
    assert_eq!(
        bela_core::ext::old_facts::specialist_fact(&c, Func::Gamma, &[c.symbol("x")], Fact::Real),
        None
    );
    let error = bela_core::take_pending_error().expect("missing facts must not be silent");
    assert!(
        matches!(error, bela_core::Error::Runtime(message) if message.contains("bela-assumptions"))
    );
    // Core old-fact deduction still works without any owner installation.
    let n = c.symbol_with("n", &[(Fact::Integer, true)]).unwrap();
    assert_eq!(bela_core::assume::facts(&n).rational(), Some(true));
}

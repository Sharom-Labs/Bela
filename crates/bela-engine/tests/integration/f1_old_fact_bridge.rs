//! F1 owns the gamma facts; the old assumptions callback remains a bridge.
use bela_core::assume::Fact;
use bela_core::{Context, Func};

#[test]
fn specialist_provider_preserves_all_three_handler_states() {
    bela_engine::install_all();
    let c = Context::new();
    let n = c
        .symbol_with("n", &[(Fact::Integer, true), (Fact::Nonnegative, true)])
        .unwrap();
    let fact = bela_core::ext::old_facts::specialist_fact;
    assert_eq!(
        fact(&c, Func::Factorial, &[n], Fact::Integer),
        Some(Some(true))
    );
    let x = c.symbol("x");
    assert_eq!(
        fact(&c, Func::Factorial, &[x.clone()], Fact::Real),
        Some(None)
    );
    assert_eq!(fact(&c, Func::Factorial, &[x], Fact::Imaginary), None);
    assert_eq!(
        fact(&c, Func::Factorial2, &[c.int(-3)], Fact::Odd),
        Some(Some(true))
    );
}

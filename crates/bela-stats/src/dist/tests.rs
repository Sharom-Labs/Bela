use super::*;

#[test]
fn a_caught_panic_restores_the_integration_hints() {
    let panicked = std::panic::catch_unwind(|| {
        with_integrate_hints(Some(IntegralHints::default()), || panic!("test"))
    });
    assert!(panicked.is_err());
    assert!(!has_kwargs());
}

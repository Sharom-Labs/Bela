use bela_core::{Context, Error, EvalfOptions, Func, take_pending_error};

#[test]
fn floating_arithmetic_is_self_contained_and_a_missing_evaluator_can_be_installed() {
    // This harness checks the production failure in a bare process even
    // when workspace feature unification supplies the test fixture.
    if std::env::var_os("BELA_TEST_OWNERS").is_some_and(|v| v == "1") {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "floating_arithmetic_is_self_contained_and_a_missing_evaluator_can_be_installed",
            ])
            .env_remove("BELA_TEST_OWNERS")
            .status()
            .unwrap();
        assert!(status.success(), "bare-kernel subprocess: {status}");
        return;
    }
    let c = Context::new();
    let sum = c.add([c.float(0.75), c.float(0.5)]).unwrap();
    assert_eq!(sum, c.float(1.25));
    assert!(take_pending_error().is_none());

    let sin = c.func_unevaluated(Func::Sin, &[c.one()]).unwrap();
    assert!(c.evalf(&sin, 15, &EvalfOptions::default()).is_err());
    assert!(matches!(
        take_pending_error(),
        Some(Error::Runtime(message)) if message.contains("bela-evalf")
    ));
    bela_evalf::install();
    let value = c.evalf(&sin, 15, &EvalfOptions::default()).unwrap();
    assert_eq!(value.to_string(), "0.841470984807897");
    assert!(take_pending_error().is_none());
}

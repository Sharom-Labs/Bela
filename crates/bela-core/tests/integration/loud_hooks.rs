//! Fresh kernel-only process: no owner crate is linked or installed.
use bela_core::ext::{ask, codegen_functions, simplify_residual};
use bela_core::{Context, Error, Func};

fn pending(owner: &str) {
    let error = bela_core::take_pending_error().expect("required hook must leave a diagnostic");
    assert!(
        matches!(error, Error::Runtime(ref message)
        if message.contains(owner) && message.contains("install")),
        "{error:?}"
    );
}

#[test]
fn assumptions_queries_do_not_pretend_no_assumptions_were_given() {
    let c = Context::new();
    let x = c.symbol("x");
    assert!(matches!(
        ask::ask(&c, &x, &c.special(bela_core::Special::True), &[], &[]),
        Err(Error::Runtime(_))
    ));
    pending("bela-assumptions");
    assert!(matches!(
        ask::is_eq(&c, &x, &c.one(), None, &[]),
        Err(Error::Runtime(_))
    ));
    pending("bela-assumptions");
}

#[test]
fn missing_speculative_proofs_cannot_be_discarded_as_false_certificates() {
    let c = Context::new();
    let x = c.symbol("x");
    assert!(!simplify_residual::exact_rational_nonzero_witness(&c, &x));
    pending("bela-simplify");
    assert!(!simplify_residual::exact_interval_nonzero_witness(&c, &x));
    pending("bela-simplify");
    // Even a caller discarding the explicit Result cannot erase the error.
    assert!(
        bela_core::ext::simplify::powsimp(
            &c,
            &x,
            false,
            bela_core::build::power_options::Combine::All,
            false
        )
        .ok()
        .is_none()
    );
    pending("bela-simplify");
}

#[test]
fn missing_codegen_evaluation_is_an_error_not_an_undefined_function() {
    let c = Context::new();
    assert!(matches!(
        c.func(Func::Expm1, &[c.symbol("x")]),
        Err(Error::Runtime(_))
    ));
    // Discarding a fallible construction must not turn it into no-rule.
    pending("bela-codegen");
    assert!(c.func(Func::Expm1, &[c.symbol("y")]).ok().is_none());
    pending("bela-codegen");
    let _ = codegen_functions::rules();
    pending("bela-codegen");
}

#[test]
fn required_sets_polys_and_series_report_their_owner_even_if_a_caller_catches_errors() {
    let c = Context::new();
    let x = c.symbol("x");
    assert!(
        bela_core::ext::sets::operations()
            .finite_set(&c, vec![x.clone()], true)
            .is_err()
    );
    pending("bela-sets");
    let _ = bela_core::ext::polys::polys().minpoly_is_zero(&c, &x);
    pending("bela-polytools");
    assert!(c.gruntz(&x, &x, &c.oo(), "+").is_err());
    pending("bela-series");
}

#[test]
fn complete_kernel_defaults_are_not_missing_owner_errors() {
    let c = Context::new();
    assert_eq!(c.func(Func::Sin, &[c.zero()]).unwrap(), c.zero());
    assert_eq!(c.simplify_measure(&c.one()), c.count_ops(&c.one()) as f64);
    bela_core::clear_caches();
    assert!(bela_core::take_pending_error().is_none());
}

#[test]
fn unknown_extension_families_report_errors_without_debug_panics() {
    let id = bela_core::ext::FamilyId(u16::MAX);
    let head = bela_core::ext::ExtHead::new(id, 0, 0);
    assert_eq!(
        bela_core::ext::family(id).name(head),
        "UnregisteredExtension"
    );
    pending("extension family owner");
}

#[test]
fn integer_parity_never_succeeds_with_a_silently_unevaluated_power() {
    let c = Context::new();
    let n = c
        .symbol_with("n", &[(bela_core::assume::Fact::Integer, true)])
        .unwrap();
    let result = c.mul([c.int(2), n]).and_then(|e| c.pow(&c.int(-1), &e));
    match result {
        Ok(value) => assert_eq!(value, c.one()),
        Err(error) => assert!(
            matches!(error, Error::Runtime(ref message)
            if message.contains("uninstalled kernel hook:") && message.contains("bela-")),
            "{error:?}"
        ),
    }
    let _ = bela_core::take_pending_error();
}

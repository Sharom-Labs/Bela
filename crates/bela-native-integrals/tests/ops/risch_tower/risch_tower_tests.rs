//! Shared receiver and error invariants independent of either adapter.
use crate::{NativeError, error_message, exception_class, native_eq};
use std::sync::{Arc, Mutex};
use bela_integrals::risch::DiffExt;
use bela_integrals::risch::RischError;
use bela_integrals::risch::extension::Given;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[test]
fn cloned_towers_keep_identity_and_snapshot_equality() {
    let c = bela_core::Context::global();
    let (x, t) = (c.symbol("risch_tower_x"), c.symbol("risch_tower_t"));
    let state = DiffExt::from_given(
        c,
        Given {
            d_list: vec![
                c.poly_new(&c.one(), &[x], None).unwrap(),
                c.poly_new(&c.one(), &[t], None).unwrap(),
            ],
            ..Given::default()
        },
    )
    .unwrap();
    let independent = Arc::new(Mutex::new(state.clone()));
    let state = Arc::new(Mutex::new(state));
    let original = bela_native_integrals_support::diffext::value(state.clone());
    let alias = original.clone();
    let independent = bela_native_integrals_support::diffext::value(independent);
    assert!(native_eq(&original, &alias));
    assert!(native_eq(&original, &independent));
    state.lock().unwrap().decrement_level().unwrap();
    assert!(native_eq(&original, &alias));
    assert!(!native_eq(&original, &independent));
}

#[test]
fn non_elementarity_retains_its_distinct_empty_exception() {
    let error = super::risch_tower::risch_error(RischError::NonElementary);
    assert!(matches!(error, NativeError::Raised {
        module: "sympy.integrals.risch",
        class: "NonElementaryIntegralException", ref args, ref message,
    } if args.is_empty() && message.is_empty()));
    assert_eq!(
        exception_class(&error),
        Some("NonElementaryIntegralException")
    );
    assert_eq!(error_message(&error), "");
    assert_eq!(error.to_string(), "");
}

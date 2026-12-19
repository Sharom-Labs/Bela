//! Isolated kernel-only behavior, without a tensor provider installation.
use bela_core::indexed::index_methods;
use bela_core::{Context, Error};

#[test]
fn absent_analysis_is_explicitly_unsupported() {
    let c = Context::new();
    let x = c.symbol("x");
    assert!(matches!(
        index_methods::get_indices(&x),
        Err(Error::Runtime(message)) if message.contains("bela-tensor")
    ));
    let _ = bela_core::take_pending_error();
    assert!(matches!(
        index_methods::get_contraction_structure(&x),
        Err(Error::Runtime(message)) if message.contains("bela-tensor")
    ));
    let _ = bela_core::take_pending_error();
    let (single, repeated) = index_methods::remove_repeated([x.clone(), x.clone()]);
    assert!(single.is_empty());
    assert_eq!(repeated, vec![x]);
}

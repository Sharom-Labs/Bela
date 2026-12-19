//! Prefix selection and wide integer scales are engine policy, not bindings.
use bela_core::{Context, Error};
use bela_physics::prelude::*;

#[test]
fn registry_scale_selection_is_ordered_lazy_and_error_preserving() {
    let c = Context::new();
    let scales = [c.integer(1_000_000), c.integer(1_048_576)];
    let index = c
        .unit_prefix_index(&c.integer(1_048_576), &mut |i| Ok(scales.get(i).cloned()))
        .unwrap();
    assert_eq!(index, Some(1));
    assert_eq!(
        c.unit_prefix_index(&c.integer(1024), &mut |i| Ok(scales.get(i).cloned()))
            .unwrap(),
        None
    );
    let first = c
        .unit_prefix_index(&scales[0], &mut |i| {
            if i == 0 {
                Ok(Some(scales[0].clone()))
            } else {
                Err(Error::Unsupported("later callback".into()))
            }
        })
        .unwrap();
    assert_eq!(first, Some(0));
    assert!(
        matches!(c.unit_prefix_index(&scales[1], &mut |_| Err(Error::Unsupported("host failure".into()))), Err(Error::Unsupported(message)) if message == "host failure")
    );
}

#[test]
fn prefix_scales_do_not_overflow_machine_integers() {
    let c = Context::new();
    let huge = c
        .unit_prefix(
            &c.symbol("huge"),
            &c.symbol("H"),
            &c.integer(130),
            &c.integer(2),
            None,
        )
        .unwrap();
    assert_eq!(
        c.unit_prefix_scale(&huge).unwrap(),
        c.integer(num_bigint::BigInt::from(1u8) << 130)
    );
    let tiny = c
        .unit_prefix(
            &c.symbol("tiny"),
            &c.symbol("T"),
            &c.integer(-130),
            &c.integer(2),
            None,
        )
        .unwrap();
    assert_eq!(
        c.mul([
            c.unit_prefix_scale(&huge).unwrap(),
            c.unit_prefix_scale(&tiny).unwrap()
        ])
        .unwrap(),
        c.one()
    );
}

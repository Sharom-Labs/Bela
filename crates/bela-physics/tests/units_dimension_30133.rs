//! Independent engine-level certificates for PR #30133 (no Python frontend).
use bela_core::{Context, Error, Func};
use bela_physics::prelude::*;

#[path = "../src/test_support.rs"]
mod test_support;

fn context() -> Context {
    test_support::install_subsystems();
    // The engine owns `Dict` construction in both adapters.
    Context::new()
}

#[test]
fn application_collection_always_returns_one_pair() {
    let c = context();
    let length = c.unit_dimension(&c.symbol("length"), None).unwrap();
    let ds = c
        .unit_dimension_system(vec![length.clone()], vec![], vec![])
        .unwrap();
    let q = c
        .unit_quantity(false, &c.symbol("q"), &c.symbol("q"), [None; 4], false)
        .unwrap();
    let mut lookup = |_: &bela_core::Expr| Ok((c.integer(7), length.clone()));
    let f = c
        .func_unevaluated(Func::Besselj, &[c.one(), c.integer(2)])
        .unwrap();
    let pair = c
        .unit_system_collect_factor_dimension(Some(&ds), &f, &mut lookup)
        .unwrap();
    assert_eq!(pair.len(), 2);
    assert_eq!(pair[1], c.unit_dimension(&c.one(), None).unwrap());
    let nested = c.mul([c.integer(3), f]).unwrap();
    assert_eq!(
        c.unit_system_collect_factor_dimension(Some(&ds), &nested, &mut lookup)
            .unwrap()
            .len(),
        2
    );
    let bad = c.func_unevaluated(Func::Besselj, &[c.one(), q]).unwrap();
    assert!(matches!(
        c.unit_system_collect_factor_dimension(Some(&ds), &bad, &mut lookup),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn scale_validation_pairs_by_key_and_compares_instance_dependencies() {
    let c = context();
    let time = c.unit_dimension(&c.symbol("time"), None).unwrap();
    let length = c.unit_dimension(&c.symbol("length"), None).unwrap();
    let ds = c
        .unit_dimension_system(
            vec![time.clone()],
            vec![length.clone()],
            vec![(length.clone(), vec![(time.clone(), c.integer(2))])],
        )
        .unwrap();
    let a = c.symbol("a");
    let missing = c.symbol("missing");
    let factors = vec![(missing.clone(), c.integer(99)), (a.clone(), c.integer(7))];
    let declarations = vec![(missing, None), (a.clone(), Some(length.clone()))];
    let mut visits = Vec::new();
    c.unit_validate_scale_factors(&ds, &factors, &declarations, &mut |factor| {
        visits.push(factor.clone());
        c.pow(&time, &c.integer(2))
    })
    .unwrap();
    assert_eq!(visits, vec![c.integer(7)]);
    assert!(
        c.unit_dimensions_equivalent(&ds, &length, &c.pow(&time, &c.integer(2)).unwrap())
            .unwrap()
    );
    assert!(matches!(
        c.unit_validate_scale_factors(&ds, &factors, &declarations, &mut |_| Ok(time.clone())),
        Err(Error::InvalidArgument(_))
    ));
    let failure = c.unit_validate_scale_factors(&ds, &factors, &declarations, &mut |_| {
        Err(Error::Unsupported("host failure".into()))
    });
    assert!(matches!(failure, Err(Error::Unsupported(message)) if message == "host failure"));
}

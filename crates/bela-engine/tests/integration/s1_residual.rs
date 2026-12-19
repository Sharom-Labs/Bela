//! Batch 1/3 source regressions for the combined phase-2 build (not run in prep).
use bela_core::assume::Fact;
use bela_core::build::memo::DISTRIBUTE_ORDER;
use bela_core::{Context, Error, Func};
#[allow(unused_imports)]
use bela_simplify::prelude::*;

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn collect_service_preserves_pairs_options_and_context_errors() {
    let c = context();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let z = c.symbol("z");
    let e = c.add_(vec![
        x.clone(),
        c.mul_(vec![x.clone(), y.clone()]),
        z.clone(),
    ]);
    let coefficient = c.add_(vec![c.one(), y]);
    let pairs = vec![(x.clone(), coefficient.clone()), (c.one(), z.clone())];
    assert_eq!(
        c.collect(&e, &[x.clone()], false, Some(true)).unwrap(),
        Err(pairs)
    );
    let before = DISTRIBUTE_ORDER.get();
    let result = c
        .collect_opts(&e, &[x.clone()], true, Some(true), !before)
        .unwrap();
    assert_eq!(
        result,
        Ok(c.add_(vec![c.mul_(vec![x.clone(), coefficient]), z]))
    );
    assert_eq!(DISTRIBUTE_ORDER.get(), before);
    let foreign = Context::new().symbol("foreign");
    assert!(matches!(
        c.collect(&foreign, &[x], true, None),
        Err(Error::ContextMismatch)
    ));
}

#[test]
fn retained_factor_and_equality_entries_reach_the_owner() {
    let c = context();
    let x = c.symbol("x");
    let e = c.add_(vec![c.mul_(vec![c.int(2), x.clone()]), c.int(2)]);
    let expected = c.raw_mul(vec![c.int(2), c.add_(vec![x.clone(), c.one()])]);
    assert_eq!(c.factor_terms(&e, false, false, true), expected);
    assert_eq!(c.gcd_terms_full(&e, true, true), expected);
    assert_eq!(c.equals(&e, &expected).unwrap(), Some(true));
    assert_eq!(
        c.equals(&x, &c.add_(vec![x.clone(), c.one()])).unwrap(),
        Some(false)
    );
    assert_eq!(c.factor_terms_r(&e, true, false, false, true), expected);
    // Former build::tests::expansion_and_factoring subcase: construction and
    // expansion stay in core; the factoring assertion belongs above S1.
    let y = c.symbol("y");
    let half = c.rational(1, 2).unwrap();
    let third = c.rational(1, 3).unwrap();
    let t = c.factor_terms_pub(&(&x * &half + &y * &third)).unwrap();
    assert_eq!(bela_core::display::to_str(&t), "(3*x + 2*y)/6");
}

#[test]
fn gamma_and_noncommutative_factoring_bodies_move_with_simplification() {
    let c = context();
    let x = c.symbol("x");
    let gamma = |e| c.func_(Func::Gamma, vec![e]);
    let ratio = c.div_(&gamma(c.add_(vec![x.clone(), c.one()])), &gamma(x.clone()));
    assert_eq!(c.gammasimp(&ratio).unwrap(), x);
    let a = c.symbol_with("A", &[(Fact::Commutative, false)]).unwrap();
    let b = c.symbol_with("B", &[(Fact::Commutative, false)]).unwrap();
    let d = c.symbol_with("C", &[(Fact::Commutative, false)]).unwrap();
    let input = c.add_(vec![
        c.mul_(vec![a.clone(), b.clone()]),
        c.mul_(vec![a.clone(), d.clone()]),
    ]);
    let expected = c.mul_(vec![a, c.add_(vec![b, d])]);
    assert_eq!(
        bela_core::ext::simplify::factor_nc(&c, &input).unwrap(),
        expected
    );
}

#[test]
fn log_stage_and_nested_owner_scopes_are_not_identity_fallbacks() {
    let c = context();
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let y = c.symbol_with("y", &[(Fact::Positive, true)]).unwrap();
    let logs = c.add_(vec![
        c.func_(Func::Log, vec![x.clone()]),
        c.func_(Func::Log, vec![y.clone()]),
    ]);
    assert_eq!(
        c.logcombine(&logs, false),
        c.func_(Func::Log, vec![c.mul_(vec![x, y])])
    );
    assert!(bela_core::ext::lifecycle::state_at_default());
    bela_simplify::radsimp::with_max_terms_error(Some("bad max_terms".into()), || {
        assert!(!bela_core::ext::lifecycle::state_at_default());
        bela_simplify::radsimp::with_max_terms_error(None, || {
            assert!(bela_core::ext::lifecycle::state_at_default());
        });
        assert!(!bela_core::ext::lifecycle::state_at_default());
    });
    assert!(bela_core::ext::lifecycle::state_at_default());
    bela_core::clear_memos();
    assert_eq!(c.equals(&c.int(1), &c.int(1)).unwrap(), Some(true));
}

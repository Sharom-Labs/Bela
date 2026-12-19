use super::*;

#[test]
fn nan_and_positive_infinite_orders_skip_integer_conversion() {
    let _g = PrecGuard::new();
    set_prec(169);
    for n in [V::nan(), V::inf()] {
        assert!(bessely(&n, &V::int(0)).unwrap().isnan());
    }
}

#[test]
fn negative_infinite_order_still_reaches_integer_conversion() {
    let _g = PrecGuard::new();
    set_prec(169);
    assert!(bessely(&V::ninf(), &V::int(0)).is_err());
}

#[test]
fn negative_order_floor_parity_remains_observable() {
    let _g = PrecGuard::new();
    set_prec(169);
    assert!(bessely(&V::f(-1.25), &V::int(0)).unwrap().eq(&V::inf()));
    assert!(bessely(&V::f(-2.25), &V::int(0)).unwrap().eq(&V::ninf()));
    assert!(bessely(&V::f(1.25), &V::int(0)).unwrap().eq(&V::ninf()));
}

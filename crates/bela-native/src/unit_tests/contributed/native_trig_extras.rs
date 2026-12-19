use super::op_native_function_support::{agrees, apply, context, error, try_apply};
use crate::Value;

#[test]
fn test_native_sinc() {
    let c = context();
    let sinc = |x, normalized| {
        try_apply("sinc", &[x], &[("normalized", Value::Bool(normalized))]).unwrap()
    };
    for normalized in [false, true] {
        assert_eq!(sinc(c.zero(), normalized), c.one());
    }
    // sin(pi*x)/(pi*x) vanishes at the nonzero integers, sin(x)/x at multiples of pi.
    assert_eq!(sinc(c.integer(3), true), c.zero());
    assert_eq!(sinc(c.pi(), false), c.zero());
    let message = error("sinc", &[c.one()], &[]);
    assert!(
        message.contains("normalized=True") && message.contains("normalized=False"),
        "{message}"
    );
}

#[test]
fn test_native_haversine() {
    agrees("haversine", |x| (1.0 - x.cos()) / 2.0, (-3.0, 3.0));
}

#[test]
fn test_native_inverse_haversine() {
    agrees("inverse_haversine", |x| (1.0 - 2.0 * x).acos(), (0.0, 1.0));
    let c = context();
    let x = c.symbol("x");
    let round_trip = apply("haversine", &[apply("inverse_haversine", &[x.clone()])]);
    assert_eq!(
        c.subs(&round_trip, &x, &c.rational(1, 3).unwrap()).unwrap(),
        c.rational(1, 3).unwrap()
    );
}

#[test]
fn test_native_versine() {
    agrees("versine", |x| 1.0 - x.cos(), (-3.0, 3.0));
}

#[test]
fn test_native_gudermannian() {
    agrees("gudermannian", |x| x.sinh().atan(), (-4.0, 4.0));
}

/// Every uncommon trigonometric function stays by name, and its derivative
/// and numerical values equal those of its unfolded definition.
#[test]
fn uncommon_trig_derivative_and_numerics_unfold_the_definition() {
    let c = context();
    let x = c.symbol("x");
    for name in ["haversine", "versine", "inverse_haversine", "gudermannian"] {
        let folded = apply(name, &[x.clone()]);
        assert_eq!(folded.to_string(), format!("{name}(x)"));
        // Head round trip: the head applied to the arguments rebuilds it.
        let bela_core::Node::Apply(head, arguments) = folded.node() else {
            panic!("{name}(x) is not an application: {folded}");
        };
        assert_eq!(c.apply(head, arguments).unwrap(), folded);
        let unfolded = c.unfold_all_definitions(&folded).unwrap();
        assert_ne!(unfolded, folded);
        let (d_folded, d_unfolded) = (
            c.diff1(&folded, &x).unwrap(),
            c.diff1(&unfolded, &x).unwrap(),
        );
        for i in 1..10 {
            let point = c.float(f64::from(i) / 10.0);
            let at = |e: &bela_core::Expr| {
                let v = c.subs(e, &x, &point).unwrap();
                c.evalf(&v, 15, &bela_core::EvalfOptions::default())
                    .unwrap()
                    .as_number()
                    .unwrap_or_else(|| panic!("{name}: {v} is not a number"))
                    .to_f64()
            };
            assert!((at(&folded) - at(&unfolded)).abs() < 1e-12, "{name}");
            assert!((at(&d_folded) - at(&d_unfolded)).abs() < 1e-12, "{name}'");
        }
    }
}

#[test]
fn uncommon_trig_expand_leaves_none_of_the_family() {
    let c = context();
    let x = c.symbol("x");
    let sum = c
        .add([
            apply("haversine", &[x.clone()]),
            apply("versine", &[apply("gudermannian", &[x.clone()])]),
            apply("inverse_haversine", &[x.clone()]),
        ])
        .unwrap();
    let ctx = crate::Ctx::new(c, &crate::NativeHost);
    let op = crate::find("native.expand").unwrap();
    let args = vec![Value::Expr(sum.clone()), Value::str("uncommon_trig")];
    let expanded = op
        .run(&ctx, &crate::bind::<&str>(op, args, []).unwrap())
        .unwrap()
        .as_expr()
        .unwrap()
        .clone();
    assert!(
        !bela_core::defined_function::has_defined(&expanded, &|_| true),
        "{expanded}"
    );
    assert_eq!(expanded, c.unfold_all_definitions(&sum).unwrap());
}

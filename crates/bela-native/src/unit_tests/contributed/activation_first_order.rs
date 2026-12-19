// `FirstOrderActivationDeGroote2016`: constants, defaults, the rate's
// behaviour, equality, and repr, natively.
use crate::class_identity::Identity;
use crate::object::{attr, class, repr};
use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr};

const KEY: &str = "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016";

fn core() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn ctx() -> Ctx<'static> {
    Ctx::new(core(), &NativeHost)
}

fn class() -> Value {
    Value::ClassIdentity(class::spec(KEY).unwrap().identity())
}

fn construct(args: Vec<Value>, kwargs: Vec<(&str, Value)>) -> Result<Value> {
    let kwargs: Vec<(String, Value)> = kwargs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    Identity::construct(
        &class::spec(KEY).unwrap().identity(),
        &ctx(),
        &args,
        &kwargs,
    )
}

fn call(op: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(op).unwrap();
    op.run(&ctx(), &bind::<&str>(op, args, [])?)
}

fn expr(obj: &Value, name: &str) -> Expr {
    let c = ctx();
    c.sympify_expr(&attr::get(&c, obj, name).unwrap()).unwrap()
}

fn defaults() -> Value {
    call(
        "FirstOrderActivationDeGroote2016.with_defaults",
        vec![class(), Value::str("m")],
    )
    .unwrap()
}

/// The rate at excitation `e` and activation `a`.
fn rate(act: &Value, e: Expr, a: Expr) -> Expr {
    let c = core();
    let rhs = call("FirstOrderActivationDeGroote2016.rhs", vec![act.clone()]).unwrap();
    let (m, _) = bela_native_matrix_support::values::get(&rhs).unwrap();
    let r = c.subs(m.get(0, 0), &expr(act, "e"), &e).unwrap();
    c.subs(&r, &expr(act, "a"), &a).unwrap()
}

fn value(e: &Expr) -> f64 {
    e.as_number().unwrap().to_f64()
}

#[test]
fn test_activation_first_order_init() {
    let c = core();
    let act = construct(
        vec![Value::str("m")],
        vec![("smoothing_rate", Value::int(10))],
    )
    .unwrap();
    // Missing constants become symbols named after the model.
    assert_eq!(expr(&act, "tau_a"), c.symbol("tau_a_m"));
    assert_eq!(expr(&act, "tau_d"), c.symbol("tau_d_m"));
    assert_eq!(expr(&act, "b"), c.int(10));
    let e = attr::set(&ctx(), &act, "smoothing_rate", Value::int(5)).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "Can't set attribute `smoothing_rate` to 5 as it is immutable and already has value 10."
    );
}

#[test]
fn test_activation_first_order_with_defaults() {
    let act = defaults();
    for (name, default) in [("tau_a", 0.015), ("tau_d", 0.060), ("b", 10.0)] {
        assert_eq!(value(&expr(&act, name)), default);
    }
}

#[test]
fn test_activation_first_order_rhs() {
    let c = core();
    let act = defaults();
    let quarter = c.rational(1, 4).unwrap();
    // No change once activation equals excitation.
    assert!(rate(&act, quarter.clone(), quarter.clone()).is_zero());
    // Activation rises toward a higher excitation and falls toward a lower.
    let rise = rate(&act, c.rational(3, 4).unwrap(), quarter.clone());
    let fall = rate(&act, c.rational(1, 8).unwrap(), quarter);
    assert!(value(&rise) > 0.0, "{rise:?}");
    assert!(value(&fall) < 0.0, "{fall:?}");
}

#[test]
fn test_activation_first_order_eq() {
    let eq = |x: &Value, y: &Value| {
        call(
            "FirstOrderActivationDeGroote2016.__eq__",
            vec![x.clone(), y.clone()],
        )
        .unwrap()
    };
    let m = construct(vec![Value::str("m")], vec![]).unwrap();
    let again = construct(vec![Value::str("m")], vec![]).unwrap();
    let other = construct(vec![Value::str("n")], vec![]).unwrap();
    assert!(matches!(eq(&m, &again), Value::Bool(true)));
    assert!(matches!(eq(&m, &other), Value::Bool(false)));
    assert!(matches!(eq(&m, &defaults()), Value::Bool(false)));
}

#[test]
fn test_activation_first_order_repr() {
    let act = construct(vec![Value::str("m")], vec![]).unwrap();
    assert_eq!(
        repr::of(&ctx(), &act).unwrap(),
        "FirstOrderActivationDeGroote2016('m', activation_time_constant=tau_a_m, \
         deactivation_time_constant=tau_d_m, smoothing_rate=b_m)"
    );
}

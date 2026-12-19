// `MusculotendonDeGroote2016` over a linear pathway, natively: the
// formulations' states, defaults, curve constants, rhs, repr and str.
use crate::class_identity::Identity;
use crate::object::{attr, class, repr};
use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr, matrix_data::Matrix};

const MODULE: &str = "sympy.physics.biomechanics.";

fn core() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn ctx() -> Ctx<'static> {
    Ctx::new(core(), &NativeHost)
}

fn class(key: &str) -> Value {
    Value::ClassIdentity(class::spec(key).unwrap().identity())
}

fn construct(key: &str, args: Vec<Value>, kwargs: Vec<(&str, Value)>) -> Result<Value> {
    let kwargs: Vec<(String, Value)> = kwargs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    Identity::construct(
        &class::spec(key).unwrap().identity(),
        &ctx(),
        &args,
        &kwargs,
    )
}

fn call(op: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(op).unwrap();
    op.run(&ctx(), &bind::<&str>(op, args, [])?)
}

fn matrix(v: &Value) -> Matrix {
    bela_native_matrix_support::matrix_support::matrix_of(&ctx(), v).unwrap()
}

fn expr(v: &Value) -> Expr {
    ctx().sympify_expr(v).unwrap()
}

/// Origin `pO` and insertion `pI`, `q(t)` apart along `N.x`.
fn pathway() -> Value {
    let c = ctx();
    let point = |name: &str| {
        construct(
            "sympy.physics.vector.point.Point",
            vec![Value::str(name)],
            vec![],
        )
    };
    let (origin, insertion) = (point("pO").unwrap(), point("pI").unwrap());
    let frame = construct(
        "sympy.physics.vector.frame.ReferenceFrame",
        vec![Value::str("N")],
        vec![],
    )
    .unwrap();
    let q = call("dynamicsymbols", vec![Value::str("q")]).unwrap();
    let offset = attr::call(
        &c,
        &attr::get(&c, &frame, "x").unwrap(),
        "__rmul__",
        vec![q],
    )
    .unwrap();
    attr::call(&c, &insertion, "set_pos", vec![origin.clone(), offset]).unwrap();
    construct(
        "sympy.physics.mechanics.pathway.LinearPathway",
        vec![origin, insertion],
        vec![],
    )
    .unwrap()
}

fn activation() -> Value {
    construct(
        &format!("{MODULE}activation.FirstOrderActivationDeGroote2016"),
        vec![Value::str("m")],
        vec![],
    )
    .unwrap()
}

fn muscle(act: &Value, formulation: Option<i64>) -> Result<Value> {
    let kwargs = match formulation {
        Some(n) => vec![("musculotendon_dynamics", Value::int(n))],
        None => vec![],
    };
    construct(
        &format!("{MODULE}musculotendon.MusculotendonDeGroote2016"),
        vec![Value::str("m"), pathway(), act.clone()],
        kwargs,
    )
}

fn get(obj: &Value, name: &str) -> Value {
    attr::get(&ctx(), obj, name).unwrap()
}

fn rhs(obj: &Value) -> Matrix {
    matrix(&attr::call(&ctx(), obj, "rhs", vec![]).unwrap())
}

#[test]
fn test_musculotendon_init() {
    let c = core();
    let act = activation();
    let m = muscle(&act, Some(1)).unwrap();
    // Fiber-length explicit: the normalized fiber length, then activation.
    let x = matrix(&get(&m, "x"));
    assert_eq!(x.rows, 2);
    assert_eq!(x.get(1, 0), &expr(&get(&act, "a")));
    assert_eq!(
        expr(&get(&m, "force")),
        c.neg(&expr(&get(&m, "_F_T"))).unwrap()
    );
    let error = |r: Result<Value>| crate::error_message(&r.unwrap_err());
    assert!(error(muscle(&act, Some(3))).is_empty());
    assert!(error(muscle(&Value::int(1), None)).contains("must be of type `ActivationBase`"),);
}

#[test]
fn test_musculotendon_with_defaults() {
    let m = call(
        "MusculotendonBase.with_defaults",
        vec![
            class(&format!("{MODULE}musculotendon.MusculotendonDeGroote2016")),
            Value::str("m"),
            pathway(),
            activation(),
        ],
    )
    .unwrap();
    for (name, value) in [("v_M_max", 10.0), ("alpha_opt", 0.0), ("beta", 0.1)] {
        let e = expr(&get(&m, name));
        assert_eq!(e.as_number().unwrap().to_f64(), value, "{name}");
    }
    assert_eq!(expr(&get(&m, "l_T_slack")), core().symbol("l_T_slack_m"));
}

#[test]
fn test_musculotendon_curves() {
    let m = muscle(&activation(), Some(1)).unwrap();
    // The abstract method's body; the concrete class's curves supply the
    // constants: tendon 4, passive fiber 2, active fiber 12, inverse
    // force-velocity 4.
    assert!(matches!(
        call("MusculotendonBase.curves", vec![m.clone()]).unwrap(),
        Value::None
    ));
    let constants = matrix(&get(&m, "_curve_constants"));
    assert_eq!(constants.rows, 22);
    assert_eq!(constants.get(0, 0), &core().symbol("c_0_fl_T_m"));
}

#[test]
fn test_musculotendon_rhs() {
    let act = activation();
    let rate = rhs(&act).get(0, 0).clone();
    // A rigid tendon adds no state: only the activation's rate.
    let rigid = rhs(&muscle(&act, None).unwrap());
    assert_eq!((rigid.rows, rigid.get(0, 0)), (1, &rate));
    let explicit = rhs(&muscle(&act, Some(1)).unwrap());
    assert_eq!((explicit.rows, explicit.get(1, 0)), (2, &rate));
}

#[test]
fn test_musculotendon_repr() {
    let m = muscle(&activation(), None).unwrap();
    let text = repr::of(&ctx(), &m).unwrap();
    assert!(
        text.starts_with(
            "MusculotendonDeGroote2016('m', pathway=LinearPathway(pO, pI), \
             activation_dynamics=FirstOrderActivationDeGroote2016('m', "
        ),
        "{text}"
    );
    assert!(
        text.contains(", tendon_slack_length=l_T_slack_m, "),
        "{text}"
    );
    assert!(
        text.ends_with(", fiber_damping_coefficient=beta_m)"),
        "{text}"
    );
}

#[test]
fn test_musculotendon_str() {
    let c = ctx();
    let m = muscle(&activation(), None).unwrap();
    let text = call("MusculotendonBase.__str__", vec![m.clone()]).unwrap();
    assert_eq!(
        c.host.to_str(&text).unwrap(),
        c.host.to_str(&get(&m, "force")).unwrap()
    );
}

use crate::{Ctx, NativeHost, Value, bind, find, function_value, unknown};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use bela_core::raw::FunctionRef;
use bela_core::{Compound, Context, Expr, Func, Node, Special};

fn run(cx: &Ctx<'_>, name: &str, args: Vec<Value>, kwargs: Vec<(&str, Value)>) -> Value {
    let op = find(name).unwrap();
    op.run(cx, &bind(op, args, kwargs).unwrap()).unwrap()
}

fn fails(cx: &Ctx<'_>, name: &str, args: Vec<Value>, kwargs: Vec<(&str, Value)>) -> String {
    let op = find(name).unwrap();
    match bind(op, args, kwargs).and_then(|a| op.run(cx, &a)) {
        Ok(v) => panic!("expected an error, got {}", v.py_str().unwrap()),
        Err(e) => e.to_string(),
    }
}

fn function(v: Value) -> FunctionRef {
    match v {
        Value::Function(f) => f,
        other => panic!("expected a function, got {}", other.py_str().unwrap()),
    }
}

fn setup() -> (&'static Context, Ctx<'static>) {
    bela_engine::install_all();
    let c = Context::global();
    (c, Ctx::new(c, &NativeHost))
}

fn int(c: &Context, n: i64) -> Value {
    Value::Expr(c.integer(n))
}

fn has_infinity(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::ComplexInfinity | Special::NaN | Special::Infinity | Special::NegativeInfinity
        )
    ) || e.args().iter().any(has_infinity)
}

/// Whether `e` (free of symbols) is defined: `Some(false)` when it is
/// infinite or not a number, `None` when it cannot be evaluated.
fn defined(c: &Context, e: &Expr) -> Option<bool> {
    if has_infinity(e) {
        return Some(false);
    }
    let value = c.eval_evalf(e, 30)?;
    if has_infinity(&value) {
        return Some(false);
    }
    let part = |f: Func| c.func(f, std::slice::from_ref(&value)).ok();
    let (re, im) = (part(Func::Re)?, part(Func::Im)?);
    (re.as_number().is_some() && im.as_number().is_some()).then_some(true)
}

/// Whether `body` is defined at `x = point`: every subterm evaluates to a
/// finite number there (evaluating the whole can hide an inner pole, as
/// `asec(tan(pi/2))` is `asec(zoo)`, which evaluates to `pi/2`).
fn defined_at(c: &Context, body: &Expr, x: &Expr, point: &Expr) -> Option<bool> {
    let mut answer = Some(true);
    for argument in body.args() {
        match defined_at(c, argument, x, point) {
            Some(false) => return Some(false),
            None => answer = None,
            Some(true) => {}
        }
    }
    match defined(c, &c.expand(&c.subs(body, x, point).ok()?).ok()?) {
        Some(false) => Some(false),
        here => answer.and(here),
    }
}

/// Whether a point is a rational combination of π and i, where exact
/// evaluation decides definedness (at radical points a pole of an inner
/// part may only be found numerically, and missed).
fn exact_point(p: &Expr) -> bool {
    match p.node() {
        Node::Number(_) => true,
        Node::Special(s) => matches!(s, Special::Pi | Special::ImaginaryUnit),
        Node::Add(args) | Node::Mul(args) => args.iter().all(exact_point),
        _ => false,
    }
}

/// A fixed-seed property runner, so regular runs are reproducible.
fn runner(cases: u32) -> TestRunner {
    TestRunner::new_with_rng(
        Config {
            cases,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    )
}

/// Whether two values agree numerically.
fn close(c: &Context, a: &Expr, b: &Expr) -> bool {
    let difference = c.func(Func::Abs, &[c.sub(a, b).unwrap()]).unwrap();
    c.eval_evalf(&difference, 30)
        .and_then(|d| d.as_number().map(|n| n.to_f64().abs() < 1e-12))
        .unwrap_or(false)
}

#[test]
fn test_function_from_formula() {
    let (c, cx) = setup();
    let (t, s) = (c.symbol("t"), c.symbol("s"));
    let square = |v: &bela_core::Expr| c.pow(v, &c.integer(2)).unwrap();
    let f = function_value::from_formula(&cx, &[t.clone()], &square(&t)).unwrap();
    // Renaming the bound variable gives the same head.
    let g = function_value::from_formula(&cx, &[s.clone()], &square(&s)).unwrap();
    assert_eq!(f, g);
    for n in -5..=5 {
        assert_eq!(f.apply(c, &[c.integer(n)]).unwrap(), c.integer(n * n));
    }
    // A body that only applies a function is that function.
    let cos = function_value::from_formula(&cx, &[t.clone()], &c.func(Func::Cos, &[t]).unwrap());
    assert_eq!(cos.unwrap(), FunctionRef::Builtin(Func::Cos));
}

#[test]
fn test_function_derivative() {
    let (c, cx) = setup();
    let sin = Value::Function(FunctionRef::Builtin(Func::Sin));
    let d = function(run(
        &cx,
        "native.Function.derivative",
        vec![sin.clone()],
        vec![],
    ));
    assert_eq!(d, FunctionRef::Builtin(Func::Cos));
    let at_zero = run(
        &cx,
        "native.Function.derivative",
        vec![sin.clone()],
        vec![("at", int(c, 0))],
    );
    assert_eq!(at_zero.as_expr().unwrap(), &c.one());
    let second = function(run(
        &cx,
        "native.Function.derivative",
        vec![sin],
        vec![("order", int(c, 2))],
    ));
    let x = c.symbol("x");
    assert_eq!(
        second.apply(c, std::slice::from_ref(&x)).unwrap(),
        c.neg(&c.func(Func::Sin, std::slice::from_ref(&x)).unwrap())
            .unwrap()
    );
    // A built-in operation's derivative is that of its definition.
    let haversine = function_value::operation(find("native.haversine").unwrap());
    let derivative = function(run(
        &cx,
        "native.Function.derivative",
        vec![haversine],
        vec![],
    ));
    let unfolded = c
        .diff1(
            &c.pow(
                &c.func(Func::Sin, &[c.mul([c.half(), x.clone()]).unwrap()])
                    .unwrap(),
                &c.integer(2),
            )
            .unwrap(),
            &x,
        )
        .unwrap();
    assert_eq!(derivative.apply(c, &[x]).unwrap(), unfolded);
}

/// A random polynomial-and-trigonometric formula in two bound symbols.
fn formula2(c: &Context, a: &Expr, b: &Expr, (kind, p, q): (u8, i64, i64)) -> Expr {
    let (p, q) = (c.integer(p), c.integer(q));
    let unary = |f: Func, e: Expr| c.func(f, &[e]).unwrap();
    let term = match kind % 4 {
        0 => c.mul([p, c.pow(a, &c.integer(2)).unwrap(), b.clone()]),
        1 => c.mul([p, unary(Func::Sin, c.mul([a.clone(), b.clone()]).unwrap())]),
        2 => c.add([
            unary(Func::Exp, c.mul([q.clone(), a.clone()]).unwrap()),
            c.mul([p, b.clone()]).unwrap(),
        ]),
        _ => c.mul([
            unary(Func::Cos, a.clone()),
            c.pow(b, &c.integer(3)).unwrap(),
        ]),
    }
    .unwrap();
    c.add([term, c.mul([q, a.clone(), b.clone()]).unwrap()])
        .unwrap()
}

/// Partial derivatives of a formula function of two arguments: the
/// function `order=(i, j)` gives equals differentiating its formula, and
/// `at=(p, q)` equals substituting the point into it.
#[test]
fn test_function_partial_derivative_properties() {
    let (c, cx) = setup();
    let (a, b) = (c.symbol("a"), c.symbol("b"));
    let mut runner = runner(16);
    let strategy = (
        (0u8..4, -3i64..=3, -3i64..=3),
        0i64..=2,
        0i64..=2,
        -4i64..=4,
        -4i64..=4,
    );
    runner
        .run(&strategy, |(shape, i, j, p, q)| {
            let body = formula2(c, &a, &b, shape);
            let f = function_value::from_formula(&cx, &[a.clone(), b.clone()], &body).unwrap();
            let order = Value::Tuple(vec![Value::int(i), Value::int(j)]);
            let partial = function(run(
                &cx,
                "native.Function.derivative",
                vec![Value::Function(f.clone())],
                vec![("order", order.clone())],
            ));
            let mut expected = body.clone();
            for _ in 0..i {
                expected = c.diff1(&expected, &a).unwrap();
            }
            for _ in 0..j {
                expected = c.diff1(&expected, &b).unwrap();
            }
            let point = [c.rational(p, 3).unwrap(), c.rational(q, 5).unwrap()];
            let substituted = c
                .subs(&c.subs(&expected, &a, &point[0]).unwrap(), &b, &point[1])
                .unwrap();
            let applied = partial.apply(c, &point).unwrap();
            prop_assert!(close(c, &applied, &substituted));
            let at = Value::Tuple(point.iter().cloned().map(Value::Expr).collect());
            let value = run(
                &cx,
                "native.Function.derivative",
                vec![Value::Function(f)],
                vec![("order", order), ("at", at)],
            );
            prop_assert!(close(c, value.as_expr().unwrap(), &applied));
            Ok(())
        })
        .unwrap();
}

#[test]
fn test_function_derivative_of_several_arguments_needs_one_order_each() {
    let (c, cx) = setup();
    let (x, t) = (c.symbol("x"), c.symbol("t"));
    let reals = c.set_singleton(Compound::Reals);
    let plane = c
        .set_rebuild(Compound::ProductSet, vec![reals.clone(), reals])
        .unwrap();
    // Not "u": the pattern tests run in parallel and declare a pattern
    // variable u, and one name holds one meaning at a time.
    let u = run(
        &cx,
        "native.Function",
        vec![Value::str("wave")],
        vec![("domain", Value::Expr(plane))],
    );
    // u_x(0, t) is the first partial derivative at (0, t).
    let value = run(
        &cx,
        "native.Function.derivative",
        vec![u.clone()],
        vec![
            ("order", Value::Tuple(vec![Value::int(1), Value::int(0)])),
            ("at", Value::Tuple(vec![int(c, 0), Value::Expr(t.clone())])),
        ],
    );
    let applied = function(u.clone()).apply(c, &[x.clone(), t]).unwrap();
    let expected = c
        .subs(&c.diff1(&applied, &x).unwrap(), &x, &c.zero())
        .unwrap();
    assert_eq!(value.as_expr().unwrap(), &expected);
    let order = |items: Vec<Value>| ("order", Value::Tuple(items));
    let message = fails(
        &cx,
        "native.Function.derivative",
        vec![u.clone()],
        vec![("order", Value::int(1))],
    );
    assert!(
        message.contains("order=(1, 0)") && message.contains("wave(...).derivative("),
        "{message}"
    );
    let message = fails(
        &cx,
        "native.Function.derivative",
        vec![u.clone()],
        vec![order(vec![Value::int(1)])],
    );
    assert!(
        message.contains("1 entry but wave takes 2 arguments"),
        "{message}"
    );
    let message = fails(
        &cx,
        "native.Function.derivative",
        vec![u],
        vec![order(vec![Value::int(1), Value::int(0)]), ("at", int(c, 0))],
    );
    assert!(message.contains("one value per argument"), "{message}");
}

fn domain(cx: &Ctx<'_>, f: Value) -> Value {
    run(cx, "native.Function.domain", vec![f], vec![])
}

fn builtin(name: &str) -> Value {
    function_value::operation(find(&format!("native.{name}")).unwrap())
}

#[test]
fn test_function_domain() {
    let (c, cx) = setup();
    let complexes = c.set_singleton(Compound::Complexes);
    let without = |points: Vec<Expr>| {
        c.set_complement(&complexes, &c.finite_set(points, true).unwrap(), true)
            .unwrap()
    };
    // A declared function has its declared domain.
    let f = run(&cx, "native.Function", vec![Value::str("domain_f")], vec![]);
    assert_eq!(
        domain(&cx, f).as_expr().unwrap(),
        &c.set_singleton(Compound::Reals)
    );
    for name in ["sin", "exp", "sqrt", "arcsin"] {
        assert_eq!(
            domain(&cx, builtin(name)).as_expr().unwrap(),
            &complexes,
            "{name}"
        );
    }
    assert_eq!(
        domain(&cx, builtin("ln")).as_expr().unwrap(),
        &without(vec![c.zero()])
    );
    let log10 = run(
        &cx,
        "native.Function.with_options",
        vec![builtin("log")],
        vec![("base", int(c, 10))],
    );
    assert_eq!(
        domain(&cx, log10).as_expr().unwrap(),
        &without(vec![c.zero()])
    );
    // Formula functions compose exactly: x ↦ log(x - 1) excludes 1.
    let x = c.symbol("x");
    let body = c.func(Func::Log, &[c.sub(&x, &c.one()).unwrap()]).unwrap();
    let shifted = function_value::from_formula(&cx, &[x.clone()], &body).unwrap();
    assert_eq!(
        domain(&cx, Value::Function(shifted)).as_expr().unwrap(),
        &without(vec![c.one()])
    );
    // Where the engine cannot analyse a function, its domain is Unknown.
    let fraction = run(
        &cx,
        "native.Function.with_options",
        vec![builtin("fractional_part")],
        vec![("rounding", Value::str("floor"))],
    );
    let unknown = domain(&cx, fraction);
    assert!(unknown::is_unknown(&unknown));
    let message = cx.truthy(&unknown).unwrap_err().to_string();
    assert!(message.contains("the domain of"), "{message}");
}

/// Random compositions of elementary functions and arithmetic in x.
fn composition() -> impl Strategy<Value = Vec<(u8, i64)>> {
    prop::collection::vec((0u8..22, 1i64..=3), 1..=3)
}

fn build(c: &Context, x: &Expr, steps: &[(u8, i64)]) -> Expr {
    use Func::*;
    let mut e = x.clone();
    for &(kind, k) in steps {
        let k = c.integer(k);
        let unary = |f: Func, e: &Expr| c.func(f, std::slice::from_ref(e)).unwrap();
        e = match kind {
            0 => unary(Exp, &e),
            1 => unary(Sin, &e),
            2 => unary(Tan, &e),
            3 => unary(Cot, &e),
            4 => unary(Sec, &e),
            5 => unary(Log, &e),
            6 => unary(Atan, &e),
            7 => unary(Atanh, &e),
            8 => unary(Tanh, &e),
            9 => unary(Coth, &e),
            10 => unary(Gamma, &e),
            11 => unary(Asec, &e),
            12 => unary(Cosh, &e),
            13 => c.pow(&e, &c.half()).unwrap(),
            14 => c.pow(&e, &c.integer(-1)).unwrap(),
            15 => c.sub(&e, &k).unwrap(),
            16 => c.add([e, k]).unwrap(),
            17 => c.mul([k, e]).unwrap(),
            18 => c.pow(&e, &c.integer(2)).unwrap(),
            19 => unary(Csc, &e),
            20 => unary(Acot, &e),
            _ => c.sub(&c.pow(&e, &c.integer(2)).unwrap(), &k).unwrap(),
        };
    }
    e
}

/// Some points of an explicit set of excluded values.
fn sample_points(c: &Context, s: &Expr, out: &mut Vec<Expr>) {
    match s.node() {
        Node::Compound(Compound::FiniteSet, points) => out.extend(points.iter().cloned()),
        Node::Compound(Compound::Union, parts) => {
            for part in parts.iter() {
                sample_points(c, part, out);
            }
        }
        Node::Compound(Compound::ImageSet, parts)
            if let Node::Compound(Compound::Lambda, lambda) = parts[0].node() =>
        {
            let n = lambda[0]
                .args()
                .first()
                .cloned()
                .unwrap_or_else(|| lambda[0].clone());
            for k in 0..3 {
                out.push(c.subs(&lambda[1], &n, &c.integer(k)).unwrap());
            }
        }
        _ => {}
    }
}

/// Formula domains agree with evaluation: at points the domain excludes
/// the formula is undefined, and at generic points membership in the
/// domain and definedness agree wherever both are decided.
#[test]
fn test_function_domain_agrees_with_sampling() {
    let (c, cx) = setup();
    let x = c.symbol("x");
    let mut runner = runner(16);
    let strategy = (composition(), -6i64..=6, 1i64..=6);
    runner
        .run(&strategy, |(steps, re, im)| {
            let body = build(c, &x, &steps);
            let f = function_value::from_formula(&cx, &[x.clone()], &body).unwrap();
            let value = domain(&cx, Value::Function(f.clone()));
            let Some(set) = value.as_expr() else {
                prop_assert!(unknown::is_unknown(&value));
                return Ok(());
            };
            if let Node::Compound(Compound::Complement, parts) = set.node() {
                let mut excluded = Vec::new();
                sample_points(c, &parts[1], &mut excluded);
                for p in excluded.into_iter().filter(exact_point) {
                    prop_assert_eq!(
                        defined_at(c, &body, &x, &p),
                        Some(false),
                        "{} at {}",
                        body,
                        p
                    );
                }
            }
            // A generic complex point (not real, not a Gaussian integer).
            let imaginary = c
                .mul([c.rational(im, 13).unwrap(), c.imaginary_unit()])
                .unwrap();
            let point = c.add([c.rational(re, 7).unwrap(), imaginary]).unwrap();
            let member = c.set_contains(set, &point).unwrap();
            let decided = member == c.boolean(true) || member == c.boolean(false);
            if let (Some(is_defined), true) = (defined_at(c, &body, &x, &point), decided) {
                prop_assert_eq!(
                    is_defined,
                    member == c.boolean(true),
                    "{} at {}",
                    body,
                    point
                );
            }
            Ok(())
        })
        .unwrap();
}

#[test]
fn test_function_with_options() {
    let (c, cx) = setup();
    let h = run(
        &cx,
        "native.Function.with_options",
        vec![Value::str("heaviside")],
        vec![("at_zero", Value::Expr(c.half()))],
    );
    assert_eq!(h.py_str().unwrap(), "heaviside.with_options(at_zero=1/2)");
    // with_options again replaces the option.
    let replaced = run(
        &cx,
        "native.Function.with_options",
        vec![h.clone()],
        vec![("at_zero", int(c, 0))],
    );
    let at_zero = |f: &Value| {
        run(
            &cx,
            "native.Function.__call__",
            vec![f.clone(), int(c, 0)],
            vec![],
        )
    };
    assert_eq!(at_zero(&h).as_expr().unwrap(), &c.half());
    assert_eq!(at_zero(&replaced).as_expr().unwrap(), &c.zero());
    let f = run(
        &cx,
        "native.Function",
        vec![Value::str("options_f")],
        vec![],
    );
    let message = fails(
        &cx,
        "native.Function.with_options",
        vec![f],
        vec![("domain", Value::None)],
    );
    assert!(
        message.contains("options_f has no keyword options"),
        "{message}"
    );
}

#[test]
fn test_function_call() {
    let (c, cx) = setup();
    let h = run(
        &cx,
        "native.Function.with_options",
        vec![builtin("heaviside")],
        vec![("at_zero", Value::Expr(c.half()))],
    );
    // The same value at the call is accepted; a different one raises.
    let same = run(
        &cx,
        "native.Function.__call__",
        vec![h.clone(), int(c, 0)],
        vec![("at_zero", Value::Expr(c.half()))],
    );
    assert_eq!(same.as_expr().unwrap(), &c.half());
    let message = fails(
        &cx,
        "native.Function.__call__",
        vec![h, int(c, 0)],
        vec![("at_zero", int(c, 0))],
    );
    assert!(message.contains("at_zero is fixed to 1/2"), "{message}");
    // A function head applies to its arguments.
    let x = c.symbol("x");
    let body = c.pow(&x, &c.integer(2)).unwrap();
    let square = function_value::from_formula(&cx, &[x.clone()], &body).unwrap();
    let nine = run(
        &cx,
        "native.Function.__call__",
        vec![Value::Function(square), int(c, 3)],
        vec![],
    );
    assert_eq!(nine.as_expr().unwrap(), &c.integer(9));
}

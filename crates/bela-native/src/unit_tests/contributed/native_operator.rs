use crate::{Ctx, Host, NativeHost, Result, Value, bind::run_op, find, unknown};
use bela_core::{Context, Expr, Func, function::FunctionHead};

type Body = fn(&Context, &Expr, &Expr) -> bela_core::Result<Expr>;

struct FormulaHost<'a> {
    c: &'a Context,
    x: &'a Expr,
    body: Body,
}

impl Host for FormulaHost<'_> {
    fn is_callable(&self, f: &Value) -> bool {
        matches!(f, Value::Str(s) if s.as_ref() == "formula")
    }
    fn call_native_view(&self, _: &Value, args: Vec<Value>) -> Result<Value> {
        let [Value::Expr(u)] = args.as_slice() else {
            panic!("a scalar formula takes one operand");
        };
        Ok(Value::Expr((self.body)(self.c, self.x, u)?))
    }
}

fn operator(c: &Context, x: &Expr, body: Body) -> Value {
    let host = FormulaHost { c, x, body };
    run_op(
        &Ctx::new(c, &host),
        find("native.Operator.from_formula").unwrap(),
        vec![Value::str("formula")],
        vec![],
    )
    .unwrap()
}

fn run(c: &Context, name: &str, args: Vec<Value>, kw: Vec<(&str, Value)>) -> Result<Value> {
    run_op(&Ctx::new(c, &NativeHost), find(name).unwrap(), args, kw)
}

fn expr(value: Value) -> Expr {
    let Value::Expr(e) = value else {
        panic!("expected an expression");
    };
    e
}

fn apply(c: &Context, op: Value, input: Expr) -> Expr {
    expr(
        run(
            c,
            "native.Operator.__call__",
            vec![op, Value::Expr(input)],
            vec![],
        )
        .unwrap(),
    )
}

fn setup() -> (Context, Expr) {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.real_dummy("x");
    (c, x)
}

fn shift(c: &Context, _: &Expr, u: &Expr) -> bela_core::Result<Expr> {
    c.add([u.clone(), c.int_(3)])
}

fn square(c: &Context, _: &Expr, u: &Expr) -> bela_core::Result<Expr> {
    c.pow(u, &c.int_(2))
}

fn diff(c: &Context, x: &Expr, u: &Expr) -> bela_core::Result<Expr> {
    c.derivative(u, &[(x.clone(), c.one())], false)
}

fn laplacian(c: &Context, x: &Expr, u: &Expr) -> bela_core::Result<Expr> {
    c.mul([
        c.int_(-1),
        c.derivative(u, &[(x.clone(), c.int_(2))], false)?,
    ])
}

fn line(c: &Context, x: &Expr) -> Value {
    Value::Dict(vec![(Value::Expr(x.clone()), Value::Expr(c.reals()))])
}

#[test]
fn test_operator_from_formula() {
    let (c, x) = setup();
    let a = operator(&c, &x, shift);
    assert_eq!(apply(&c, a.clone(), c.int_(2)), c.int_(5));
    assert_eq!(apply(&c, a, c.int_(-4)), c.int_(-1));
}

#[test]
fn test_operator_apply() {
    let (c, x) = setup();
    let a = operator(&c, &x, diff);
    let sin = c.func_r(Func::Sin, vec![x.clone()]).unwrap();
    let cos = c.func_r(Func::Cos, vec![x]).unwrap();
    assert_eq!(apply(&c, a, sin), cos);
}

#[test]
fn test_operator_compose() {
    let (c, x) = setup();
    let a = operator(&c, &x, square);
    let b = operator(&c, &x, shift);
    let q = run(&c, "native.Operator.__mul__", vec![a, b], vec![]).unwrap();
    assert_eq!(apply(&c, q, c.int_(1)), c.int_(16));
}

#[test]
fn test_operator_is_linear() {
    let (c, x) = setup();
    let a = operator(&c, &x, |c, _, u| c.func_r(Func::Exp, vec![u.clone()]));
    assert!(unknown::is_unknown(
        &run(&c, "native.Operator.is_linear", vec![a], vec![]).unwrap()
    ));
}

#[test]
fn test_operator_adjoint() {
    let (c, x) = setup();
    let a = operator(&c, &x, |c, x, u| c.mul([x.clone(), diff(c, x, u)?]));
    let adjoint = run(&c, "native.Operator.adjoint", vec![a], vec![]).unwrap();
    // Integrating x f' against a compactly supported constant test locally
    // gives the zeroth-order term -1, which cannot be dropped.
    assert_eq!(apply(&c, adjoint, c.one()), c.int_(-1));
}

#[test]
fn test_operator_is_self_adjoint() {
    let (c, x) = setup();
    let a = operator(&c, &x, laplacian);
    let over = Value::Dict(vec![(
        Value::Expr(x),
        Value::Tuple(vec![Value::int(0), Value::int(1)]),
    )]);
    let result = run(
        &c,
        "native.Operator.is_self_adjoint",
        vec![a],
        vec![("over", over)],
    )
    .unwrap();
    assert!(unknown::is_unknown(&result)); // Formal symmetry does not specify endpoint conditions.
}

#[test]
fn test_operator_eigenvalue() {
    let (c, x) = setup();
    let a = operator(&c, &x, |c, x, u| {
        let v = c.add([c.int_(3), c.mul([c.int_(8), c.pow(x, &c.int_(2))?])?])?;
        c.add([
            c.mul([c.int_(2), laplacian(c, x, u)?])?,
            c.mul([v, u.clone()])?,
        ])
    });
    // -2 D² + 8x² + 3 has frequency factor √(2·8) and additive offset 3.
    assert_eq!(
        expr(
            run(
                &c,
                "native.Operator.eigenvalue",
                vec![a],
                vec![("index", Value::int(3)), ("over", line(&c, &x))]
            )
            .unwrap()
        ),
        c.int_(31)
    );
}

#[test]
fn test_operator_eigenvalues() {
    let (c, x) = setup();
    let a = operator(&c, &x, laplacian);
    let end = c.mul([c.int_(2), c.pi()]).unwrap();
    let u = FunctionHead::undefined("box_boundary_u", &[]).unwrap();
    let at = |x| Value::Expr(c.apply(&u, &[x]).unwrap());
    let over = Value::Dict(vec![(
        Value::Expr(x),
        Value::Tuple(vec![Value::int(0), Value::Expr(end.clone())]),
    )]);
    let given = Value::Dict(vec![
        (at(c.zero()), Value::int(0)),
        (at(end), Value::int(0)),
    ]);
    let Value::Tuple(values) = run(
        &c,
        "native.Operator.eigenvalues",
        vec![a],
        vec![("count", Value::int(2)), ("over", over), ("given", given)],
    )
    .unwrap() else {
        panic!("expected the ordered prefix");
    };
    assert_eq!(
        values.into_iter().map(expr).collect::<Vec<_>>(),
        vec![c.rational(1i64, 4i64).unwrap(), c.one()]
    );
}

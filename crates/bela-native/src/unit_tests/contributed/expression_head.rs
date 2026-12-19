// `native.head`, and helpers shared by the tests of the other structure
// operations (`super::op_expression_head`).
use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr, Func};

pub(super) fn context() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

/// `native.<name>(args..., **keywords)`.
pub(super) fn call_with(
    name: &str,
    args: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let ctx = Ctx::new(context(), &NativeHost);
    let op = find(&format!("native.{name}")).unwrap();
    op.run(&ctx, &bind(op, args, keywords)?)
}

pub(super) fn call(name: &str, args: Vec<Value>) -> Result<Value> {
    call_with(name, args, Vec::new())
}

/// The expression `native.<name>(e)` returns.
pub(super) fn of(name: &str, e: &Expr) -> Result<Expr> {
    Ok(expr(call(name, vec![Value::Expr(e.clone())])?))
}

pub(super) fn expr(v: Value) -> Expr {
    v.as_expr().expect("an expression").clone()
}

/// The items of a tuple, or of a stream drained to its end.
pub(super) fn items(v: Value) -> Vec<Value> {
    match v {
        Value::Tuple(items) => items,
        Value::Iter(next) => {
            let mut next = next.lock().unwrap();
            std::iter::from_fn(|| next().unwrap()).collect()
        }
        _ => panic!("expected a tuple or a stream"),
    }
}

pub(super) fn path(indices: &[i64]) -> Value {
    Value::Tuple(indices.iter().map(|&i| Value::int(i)).collect())
}

pub(super) fn sin(e: &Expr) -> Expr {
    context().func(Func::Sin, std::slice::from_ref(e)).unwrap()
}

/// `sin(x + 1)**x * y`: a sum, a product, a power and a function.
pub(super) fn sample() -> Expr {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let inner = c.add([x.clone(), c.one()]).unwrap();
    c.mul([c.pow(&sin(&inner), &x).unwrap(), y]).unwrap()
}

#[test]
fn test_expression_head() {
    // Every non-leaf subexpression is its head applied to its arguments.
    let walk = call_with(
        "walk",
        vec![Value::Expr(sample())],
        vec![("unique", Value::Bool(true))],
    );
    let mut rebuilt = 0;
    for node in items(walk.unwrap()).into_iter().map(expr) {
        let arguments = items(call("arguments", vec![Value::Expr(node.clone())]).unwrap());
        let head = call("head", vec![Value::Expr(node.clone())]).unwrap();
        if arguments.is_empty() {
            // A leaf's head has nothing to rebuild from.
            let y = Value::Expr(context().symbol("y"));
            assert!(call("apply_head", vec![head, y]).is_err());
            continue;
        }
        let mut applied = vec![head];
        applied.extend(arguments);
        assert_eq!(expr(call("apply_head", applied).unwrap()), node);
        rebuilt += 1;
    }
    assert_eq!(rebuilt, 4);
}

use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Compound, Context, Node, raw::FunctionRef};

#[test]
fn test_function_definedness() {
    bela_engine::install_all();
    let c = Context::new();
    let cx = Ctx::new(&c, &NativeHost);
    let run = |name, args| {
        let op = find(name).unwrap();
        op.run(&cx, &bind::<&str>(op, args, []).unwrap()).unwrap()
    };
    let Value::Function(FunctionRef::Head(f)) = run("native.Function", vec![Value::str("f")])
    else {
        panic!("expected a function head");
    };
    let x = c.symbol("x");
    let application = c.apply(&f, std::slice::from_ref(&x)).unwrap();
    let Value::Tuple(conditions) = run("function_definedness", vec![Value::Expr(application)])
    else {
        panic!("expected input premises");
    };
    let [condition] = conditions.as_slice() else {
        panic!("expected one premise for x");
    };
    let condition = condition.as_expr().unwrap();
    assert!(matches!(
        condition.node(),
        Node::Compound(Compound::Contains, _)
    ));
    assert_eq!(condition.args(), [x, c.set_singleton(Compound::Reals)]);
}

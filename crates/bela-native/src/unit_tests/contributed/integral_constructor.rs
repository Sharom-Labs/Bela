use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Compound, Context, Node};

#[test]
fn test_integral_constructor() {
    bela_engine::install_all();
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let op = find("Integral").unwrap();
    let x = c.symbol("x");
    let call = |body| {
        op.run(
            &ctx,
            &bind::<&str>(op, vec![Value::Expr(body)], []).unwrap(),
        )
    };
    let Value::Expr(integral) = call(x.clone()).unwrap() else {
        panic!("expected an unevaluated integral")
    };
    assert!(matches!(
        integral.node(),
        Node::Compound(Compound::Integral, _)
    ));
    assert_eq!(integral.args()[1].args(), &[x]);
    assert!(
        call(c.int(2)).is_err(),
        "a constant has no inferable variable"
    );
}

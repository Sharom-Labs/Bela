use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Compound, Context, Node};

#[test]
fn test_sum_constructor() {
    bela_engine::install_all();
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let op = find("Sum").unwrap();
    let x = c.symbol("x");
    let index = Value::Expr(x.clone());
    let limit = Value::Tuple(vec![index.clone(), Value::int(1), Value::int(3)]);
    let call = |limit| {
        op.run(
            &ctx,
            &bind::<&str>(op, vec![index.clone(), limit], []).unwrap(),
        )
    };
    let Value::Expr(sum) = call(limit).unwrap() else {
        panic!("expected an unevaluated sum")
    };
    assert!(matches!(sum.node(), Node::Compound(Compound::Sum, _)));
    assert_eq!(sum.args()[1].args(), &[x, c.int(1), c.int(3)]);
    assert!(
        call(index.clone()).is_err(),
        "a bare index omits both bounds"
    );
}

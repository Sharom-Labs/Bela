use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{
    Context,
    assume::{Fact, ask},
};

#[test]
fn test_declare_symbols() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.symbols").unwrap();
    let run = |s| {
        op.run(
            &ctx,
            &bind(
                op,
                vec![Value::str(s)],
                [(
                    "domain",
                    Value::Expr(c.set_singleton(bela_core::Compound::Integers)),
                )],
            )
            .unwrap(),
        )
    };
    let Value::Tuple(names) = run("p0:3").unwrap() else {
        panic!("expected a tuple")
    };
    for (i, p) in names.iter().enumerate() {
        assert_eq!(p.py_str().unwrap(), format!("p{i}"));
        assert_eq!(ask(p.as_expr().unwrap(), Fact::Integer), Some(true));
    }
    assert!(run("p").unwrap_err().to_string().contains("use Symbol"));
}

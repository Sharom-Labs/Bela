use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, predicate::Pred};

#[test]
fn test_ask_justified() {
    let core = Context::global();
    let ctx = Ctx::new(core, &NativeHost);
    let x = core.symbol("x");
    let premise = core.q(Pred::Positive, std::slice::from_ref(&x));
    let op = find("assumptions.ask_justified").unwrap();
    let call = |args| op.run(&ctx, &bind::<&str>(op, args, []).unwrap());
    let Value::Dict(record) = call(vec![
        Value::Expr(core.q(Pred::Real, std::slice::from_ref(&x))),
        Value::Expr(premise),
    ])
    .unwrap() else {
        panic!("expected a proof record")
    };
    let field = |name| {
        record.iter().find_map(|(key, value)| {
            matches!(key, Value::Str(key) if key.as_ref() == name).then_some(value)
        })
    };
    assert!(matches!(field("status"), Some(Value::Str(status)) if status.as_ref() == "proved"));
    assert!(matches!(field("answer"), Some(Value::Bool(true))));
    assert!(matches!(field("core"), Some(Value::List(items)) if items.len() == 1));
    let error = call(vec![Value::Expr(x)]).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("TypeError"));
}

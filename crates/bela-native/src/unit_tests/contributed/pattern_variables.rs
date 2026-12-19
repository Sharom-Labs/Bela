use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_pattern_variables() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.pattern_variables").unwrap();
    let a = bind(op, vec![Value::str("u, v w")], [] as [(&str, Value); 0]).unwrap();
    let Value::Tuple(items) = op.run(&ctx, &a).unwrap() else {
        panic!("expected a tuple of pattern variables")
    };
    assert_eq!(items.len(), 3);
    let names: Vec<String> = items
        .iter()
        .map(|v| match v.as_expr().unwrap().node() {
            bela_core::Node::Symbol(s) if s.is_wild() => s.name().to_string(),
            _ => panic!("expected a pattern variable"),
        })
        .collect();
    assert_eq!(names, ["u", "v", "w"]);
}

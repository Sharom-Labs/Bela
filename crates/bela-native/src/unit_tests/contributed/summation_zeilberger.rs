use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Func};

fn evidence(ctx: &Ctx<'_>, name: &str, args: Vec<Value>) -> String {
    let qualified = format!("sympy_bela.ext.summation.{name}");
    let op = find(&qualified).unwrap();
    assert!(std::ptr::eq(
        op,
        find(&format!("ext.summation.{name}")).unwrap()
    ));
    let Value::Dict(fields) = op.run(ctx, &bind::<&str>(op, args, []).unwrap()).unwrap() else {
        panic!("expected a certificate envelope");
    };
    fields
        .into_iter()
        .find_map(|(key, value)| match (key, value) {
            (Value::Str(key), Value::Str(value)) if key.as_ref() == "evidence" => {
                Some(value.to_string())
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn test_summation_zeilberger() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let k = c.symbol("k");
    let n = c.symbol("n");
    let term = c
        .func_unevaluated(Func::Binomial, &[n.clone(), k.clone()])
        .unwrap();
    let run = |term| {
        evidence(
            &ctx,
            "zeilberger",
            vec![
                Value::Expr(term),
                Value::Expr(n.clone()),
                Value::Expr(k.clone()),
            ],
        )
    };
    assert_eq!(run(term), "proved");
    assert_eq!(run(k.clone()), "unsupported");
}

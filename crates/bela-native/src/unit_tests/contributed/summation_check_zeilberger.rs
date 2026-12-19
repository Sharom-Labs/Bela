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
fn test_summation_check_zeilberger() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let k = c.symbol("k");
    let n = c.symbol("n");
    let term = c
        .func_unevaluated(Func::Binomial, &[n.clone(), k.clone()])
        .unwrap();
    // For the unit-mass summand binomial(0,k), S(n+1)-S(n) is zero.
    let unit_mass = c
        .func_unevaluated(Func::Binomial, &[c.int(0), k.clone()])
        .unwrap();
    let run = |term, den| {
        evidence(
            &ctx,
            "check_zeilberger",
            vec![
                Value::Expr(term),
                Value::Expr(n.clone()),
                Value::Expr(k.clone()),
                Value::Tuple(vec![Value::int(-1), Value::int(1)]),
                Value::Tuple(vec![Value::int(1)]),
                Value::int(0),
                Value::int(0),
                Value::int(den),
            ],
        )
    };
    assert_eq!(run(unit_mass.clone(), 1), "proved");
    assert_eq!(run(unit_mass, 0), "failed");
    assert_eq!(run(term, 1), "failed");
}

use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};
use bela_core::Func;

#[test]
fn test_native_rewrite() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let cosh = c.func(Func::Cosh, std::slice::from_ref(&x)).unwrap();
    let run = |input| {
        call(
            &ctx,
            "native.rewrite",
            vec![Value::Expr(input), Value::Class("exp".into())],
        )
    };
    let out = run(cosh.clone()).unwrap();
    let exp_x = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    let exp_neg_x = c.func(Func::Exp, &[c.sub(&c.zero(), &x).unwrap()]).unwrap();
    let expected = c
        .div(&c.add([exp_x, exp_neg_x]).unwrap(), &c.integer(2))
        .unwrap();
    let difference = c.sub(out.as_expr().unwrap(), &expected).unwrap();
    assert_eq!(c.expand(&difference).unwrap(), c.zero());

    let log = c.func(Func::Log, &[x]).unwrap();
    assert!(run(c.add([cosh, log]).unwrap()).is_err());
}

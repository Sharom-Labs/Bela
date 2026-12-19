use crate::{Ctx, NativeHost, Value, bind::run_op, find, function_value};
use bela_core::{Context, Func};

#[test]
fn test_expression_transform() {
    bela_engine::install_all();
    let cx = Context::new();
    let c = Ctx::new(&cx, &NativeHost);
    let t = cx.real_dummy("t");
    let f = cx.func_r(Func::Exp, vec![cx.neg(&t).unwrap()]).unwrap();
    let result = run_op(
        &c,
        find("native.transform").unwrap(),
        vec![Value::Expr(f), Value::str("laplace"), Value::Expr(t)],
        vec![],
    )
    .unwrap();
    let value = function_value::call(&c, &result, vec![Value::int(1)], vec![]).unwrap();
    assert_eq!(c.convert(&value).unwrap(), cx.rational(1, 2).unwrap());
}

#[test]
fn test_function_transform() {
    bela_engine::install_all();
    let cx = Context::new();
    let c = Ctx::new(&cx, &NativeHost);
    let t = cx.real_dummy("t");
    let f =
        Value::Function(function_value::from_formula(&c, std::slice::from_ref(&t), &t).unwrap());
    let result = run_op(
        &c,
        find("Function.transform").unwrap(),
        vec![f, Value::str("laplace")],
        vec![],
    )
    .unwrap();
    let value = function_value::call(&c, &result, vec![Value::int(2)], vec![]).unwrap();
    assert_eq!(c.convert(&value).unwrap(), cx.rational(1, 4).unwrap());
}

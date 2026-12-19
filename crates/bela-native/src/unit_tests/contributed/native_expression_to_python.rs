use super::op_native_algebra_support::{call, context};
use crate::{Ctx, NativeHost, Value};
use bela_core::{Compound, Func};

#[test]
fn test_native_expression_to_python() {
    let c = context();
    let x = c
        .symbol_with_declared_domain("python_source", &c.set_singleton(Compound::Complexes), &[])
        .unwrap();
    let sine = c.func(Func::Sin, &[x.clone()]).unwrap();
    let num = c.pow(&sine, &c.integer(2)).unwrap();
    let den = c.add([x, c.one()]).unwrap();
    let input = c.div(&num, &den).unwrap();
    let result = call(
        &Ctx::new(c, &NativeHost),
        "native.to_python",
        vec![Value::Expr(input)],
    )
    .unwrap();
    assert_eq!(
        result.as_str(),
        Some("sin(python_source)**2/(python_source + 1)")
    );
}

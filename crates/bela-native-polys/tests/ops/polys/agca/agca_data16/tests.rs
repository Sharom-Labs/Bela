use super::*;
use crate::{NativeHost, bind::bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn run(c: &Ctx<'_>, op: &'static Op, left: Value, right: Value) -> Value {
    op.run(
        c,
        &bind::<String>(op, vec![Value::None, left, right], vec![]).unwrap(),
    )
    .unwrap()
}

#[test]
fn native_data_operators_keep_primitive_kinds() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let result = run(&c, &MODULEELEMENT_DIV, Value::int(5), Value::int(2));
    assert!(matches!(result, Value::Float(value) if value == 2.5));
    let result = run(&c, &MODULEELEMENT_MUL, Value::str("ab"), Value::int(3));
    assert!(matches!(result, Value::Str(value) if value.as_ref() == "ababab"));
    let result = run(&c, &MODULEELEMENT_EQ, Value::int(5), Value::int(2));
    assert!(matches!(result, Value::Bool(false)));
}

#[test]
fn native_free_data_truncates_zip_and_divides_lazily() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let result = run(
        &c,
        &FREEMODULEELEMENT_ADD,
        Value::Tuple(vec![Value::int(1), Value::int(2)]),
        Value::Tuple(vec![Value::int(4)]),
    );
    assert!(crate::native_eq(
        &result,
        &Value::Tuple(vec![Value::int(5)])
    ));
    let result = run(
        &c,
        &FREEMODULEELEMENT_DIV,
        Value::Tuple(vec![]),
        Value::int(0),
    );
    assert!(matches!(result, Value::Tuple(items) if items.is_empty()));
}

use super::*;
use crate::{
    NativeHost,
    object::{attr, instance, iter},
};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[test]
fn native_construction_is_a_general_product_order() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let lex = Value::Shared(
        instance::new(
            &super::super::order_object15::LEX_CLASS,
            super::super::order_object15::LEX_CLASS.identity(),
        )
        .object(),
    );
    let grlex = Value::Shared(
        instance::new(
            &super::super::order_object15::GRLEX_CLASS,
            super::super::order_object15::GRLEX_CLASS.identity(),
        )
        .object(),
    );
    let construct = |top| {
        base::construct(
            &c,
            &Value::ClassIdentity(CLASS.identity()),
            vec![lex.clone(), grlex.clone(), Value::Bool(top)],
            vec![],
        )
        .unwrap()
    };
    let first = construct(true);
    let second = construct(true);
    assert!(!c.host.same_object(&first, &second));
    let parts = iter::items(&c, &attr::get(&c, &first, "args").unwrap()).unwrap();
    assert_eq!(parts.len(), 2);
    assert!(c.host.same_object(
        &slot::get_item(&c, &parts[0], &Value::int(1)).unwrap(),
        &selector("_subs1")
    ));
    let result = base::construct(
        &c,
        &first,
        vec![Value::Tuple(vec![
            Value::int(2),
            Value::int(3),
            Value::int(4),
        ])],
        vec![],
    )
    .unwrap();
    assert_eq!(result.py_repr().unwrap(), "((7, (3, 4)), 2)");
    let result = base::construct(
        &c,
        &construct(false),
        vec![Value::Tuple(vec![
            Value::int(2),
            Value::int(3),
            Value::int(4),
        ])],
        vec![],
    )
    .unwrap();
    assert_eq!(result.py_repr().unwrap(), "(2, (7, (3, 4)))");
    assert!(
        c.host
            .truthy(&attr::call(&c, &first, "__eq__", vec![second]).unwrap())
            .unwrap()
    );
}

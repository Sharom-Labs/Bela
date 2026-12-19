use super::*;
use crate::{NativeHost, object::slot};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
fn run(c: &Ctx<'_>, op: &'static Op, arguments: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, arguments, Vec::<(String, Value)>::new()).unwrap(),
    )
    .unwrap()
}
fn owner(class: &'static ClassSpec) -> Value {
    Value::Shared(instance::new(class, class.identity()).object())
}
#[test]
fn native_orders_use_general_state_and_inherited_source_slots() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let lex = owner(&LEX_CLASS);
    let other = owner(&LEX_CLASS);
    assert!(
        c.host
            .instance_of(&lex, &Value::ClassIdentity(BASE_CLASS.identity()))
            .unwrap()
    );
    assert!(crate::native_eq(
        &run(&c, &MONOMIALORDER_DUNDER_EQ, vec![lex.clone(), other]),
        &Value::Bool(true)
    ));
    let hash = run(&c, &MONOMIALORDER_DUNDER_HASH, vec![lex.clone()]);
    assert!(crate::native_eq(
        &hash,
        &Value::int(crate::object::key::hash(&Value::ClassIdentity(LEX_CLASS.identity())).unwrap())
    ));
    assert!(crate::native_eq(
        &run(&c, &MONOMIALORDER_DUNDER_REPR, vec![lex.clone()]),
        &Value::str("LexOrder()")
    ));
    attr::set(&c, &lex, "alias", Value::str("custom")).unwrap();
    assert!(crate::native_eq(
        &run(&c, &MONOMIALORDER_DUNDER_STR, vec![lex.clone()]),
        &Value::str("custom")
    ));
    assert_eq!(
        canonical(&c, &lex).unwrap(),
        Some(bela_polys::orderings::MonomialOrder::Lex)
    );
}
#[test]
fn native_keys_preserve_list_aliases_and_iterator_consumption() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let list = Value::Shared(crate::object::list::new(vec![Value::int(2), Value::int(3)]).object());
    let lex = run(
        &c,
        &LEXORDER_DUNDER_CALL,
        vec![owner(&LEX_CLASS), list.clone()],
    );
    assert!(c.host.same_object(&lex, &list));
    let grlex = run(
        &c,
        &GRADEDLEXORDER_DUNDER_CALL,
        vec![owner(&GRLEX_CLASS), list.clone()],
    );
    let parts = iter::items(&c, &grlex).unwrap();
    assert!(crate::native_eq(&parts[0], &Value::int(5)));
    assert!(c.host.same_object(&parts[1], &list));
    let iterator = iter::of(&c, &list).unwrap();
    let reverse = run(
        &c,
        &REVERSEDGRADEDLEXORDER_DUNDER_CALL,
        vec![owner(&GREVLEX_CLASS), iterator],
    );
    assert!(crate::native_eq(
        &reverse,
        &Value::Tuple(vec![Value::int(5), Value::Tuple(vec![])])
    ));
}
#[test]
fn native_product_hash_law_and_live_inverse_field() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let product = owner(&PRODUCT_CLASS);
    run(&c, &PRODUCTORDER_DUNDER_INIT, vec![product.clone()]);
    assert!(crate::native_eq(
        &product_global(&c, &product).unwrap(),
        &Value::Bool(true)
    ));
    let data = Value::Tuple(vec![
        Value::ClassIdentity(PRODUCT_CLASS.identity()),
        Value::Tuple(vec![]),
    ]);
    assert!(crate::native_eq(
        &run(&c, &PRODUCTORDER_DUNDER_HASH, vec![product]),
        &Value::int(crate::object::key::hash(&data).unwrap())
    ));
    let inverse = owner(&INVERSE_CLASS);
    run(
        &c,
        &INVERSEORDER_DUNDER_INIT,
        vec![inverse.clone(), owner(&GRLEX_CLASS)],
    );
    let key = run(
        &c,
        &INVERSEORDER_DUNDER_CALL,
        vec![
            inverse.clone(),
            Value::Tuple(vec![Value::int(2), Value::int(3)]),
        ],
    );
    assert!(crate::native_eq(
        &key,
        &Value::Tuple(vec![
            Value::int(-5),
            Value::Tuple(vec![Value::int(-2), Value::int(-3)])
        ])
    ));
    attr::set(&c, &inverse, "O", owner(&LEX_CLASS)).unwrap();
    assert_eq!(
        canonical(&c, &inverse).unwrap(),
        Some(bela_polys::orderings::MonomialOrder::Ilex)
    );
}
#[test]
fn native_product_builder_uses_the_general_index_selector() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let x = Value::Expr(c.core.symbol("x"));
    let y = Value::Expr(c.core.symbol("y"));
    let product = run(
        &c,
        &BUILD_PRODUCT_ORDER,
        vec![
            Value::Tuple(vec![
                Value::Tuple(vec![Value::str("lex"), x.clone()]),
                Value::Tuple(vec![Value::str("grlex"), y.clone()]),
            ]),
            Value::Tuple(vec![x, y]),
        ],
    );
    let key = base::construct(
        &c,
        &product,
        vec![Value::Tuple(vec![Value::int(2), Value::int(3)])],
        vec![],
    )
    .unwrap();
    assert!(crate::native_eq(
        &key,
        &Value::Tuple(vec![
            Value::Tuple(vec![Value::int(2)]),
            Value::Tuple(vec![Value::int(3), Value::Tuple(vec![Value::int(3)])])
        ])
    ));
    let args = attr::get(&c, &product, "args").unwrap();
    let pair = slot::get_item(&c, &args, &Value::int(0)).unwrap();
    let selector = slot::get_item(&c, &pair, &Value::int(1)).unwrap();
    assert!(instance::of(&selector).is_some());
}

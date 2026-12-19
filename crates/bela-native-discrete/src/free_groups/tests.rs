use super::*;
use crate::ops::free_groups::{FREE_GROUP, FREE_GROUP_NEW, XFREE_GROUP};
use crate::{Ctx, NativeHost, Op, bind};
use bela_core::Context;

fn run(op: &'static Op, positional: Vec<Value>) -> Result<Value> {
    let args = bind(op, positional, Vec::<(String, Value)>::new())?;
    op.run(&Ctx::new(Context::global(), &NativeHost), &args)
}

#[test]
fn flat_and_nested_generator_results_keep_distinct_value_kinds() {
    let result = run(&FREE_GROUP, vec![Value::str("x,y")]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators (x, y)>, x, y)"
    );
    let Value::Tuple(items) = result else {
        panic!("tuple result")
    };
    let Some(group) = GROUP.retain(&items[0]) else {
        panic!("group handle")
    };
    let Some(word) = WORD.get(&items[1]) else {
        panic!("word handle")
    };
    assert!(Arc::ptr_eq(&group, &word.group));
    assert_eq!(group.rank(), 2);
    assert!(
        items[1].to_expr().is_none(),
        "a word must not become a Symbol"
    );
    let result = run(&XFREE_GROUP, vec![Value::str("x,y")]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators (x, y)>, (x, y))"
    );
}

#[test]
fn false_values_construct_the_empty_alphabet_before_type_checks() {
    for symbols in [
        Value::None,
        Value::Bool(false),
        Value::int(0),
        Value::Float(0.0),
        Value::str(""),
    ] {
        let result = run(&FREE_GROUP, vec![symbols]).unwrap();
        assert_eq!(
            result.py_repr().unwrap(),
            "(<free group on the generators ()>,)"
        );
    }
}

#[test]
fn symbol_ranges_duplicates_and_tuple_names_are_not_flattened() {
    let result = run(&XFREE_GROUP, vec![Value::str("q:3")]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators (q0, q1, q2)>, (q0, q1, q2))"
    );
    let result = run(
        &FREE_GROUP,
        vec![Value::List(vec![Value::str("x"), Value::str("x")])],
    )
    .unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators (x, x)>, x, x)"
    );
    let result = run(&FREE_GROUP, vec![Value::List(vec![Value::str("x,y")])]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators ((x, y),)>, (x, y))"
    );
}

#[test]
fn generator_words_can_name_a_new_group_but_identity_names_no_generators() {
    let Value::Tuple(items) = run(&FREE_GROUP, vec![Value::str("nested_x")]).unwrap() else {
        panic!("tuple")
    };
    let result = run(&FREE_GROUP, vec![items[1].clone()]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators (nested_x,)>, nested_x)"
    );
    let Some(group) = GROUP.retain(&items[0]) else {
        panic!("group")
    };
    let identity = WORD.value(Arc::new(FreeWordValue {
        group: group.clone(),
        generator_index: None,
        array_form: vec![],
    }));
    let result = run(&FREE_GROUP, vec![identity]).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "(<free group on the generators ()>,)"
    );
}

#[test]
fn constructor_validates_symbols_before_reading_the_class_name() {
    let error = run(&FREE_GROUP_NEW, vec![Value::None, Value::int(2)]).unwrap_err();
    assert!(matches!(
        error,
        NativeError::Core(Error::InvalidArgument(_))
    ));
    let error = run(&FREE_GROUP_NEW, vec![Value::None, Value::str("x")]).unwrap_err();
    assert!(
        matches!(error, NativeError::Core(Error::Attribute(ref message)) if message == "'NoneType' object has no attribute '__name__'")
    );
}

#[test]
fn repeated_constructors_intern_the_native_group() {
    let cls = || Value::Class(Arc::from("FreeGroup"));
    let Some(first) =
        GROUP.retain(&run(&FREE_GROUP_NEW, vec![cls(), Value::str("cached_fg_x")]).unwrap())
    else {
        panic!("group")
    };
    let Some(second) =
        GROUP.retain(&run(&FREE_GROUP_NEW, vec![cls(), Value::str("cached_fg_x")]).unwrap())
    else {
        panic!("group")
    };
    assert!(Arc::ptr_eq(&first, &second));
}

/// A group on the given symbols of `c`, with a chosen cache hash.
fn group_with_hash(c: &Context, names: &[&str], hash: i64) -> Arc<FreeGroupValue> {
    let items: Vec<Value> = names.iter().map(|n| Value::Expr(c.symbol(n))).collect();
    Arc::new(FreeGroupValue {
        symbols: Value::Tuple(items.clone()),
        symbol_items: items,
        hash,
    })
}

fn interned(group: Arc<FreeGroupValue>) -> Arc<FreeGroupValue> {
    GROUP.retain(&intern(group).unwrap()).expect("a group")
}

#[test]
fn the_group_cache_returns_only_the_group_asked_for() {
    // groups whose cache hashes collide, or with the same symbols in
    // another store, are different groups.
    let hash = 0x7180_7180;
    let c = Context::global();
    let other = Context::new();
    let xy = interned(group_with_hash(c, &["t0718_x", "t0718_y"], hash));
    let ab = interned(group_with_hash(c, &["t0718_a", "t0718_b"], hash));
    let xy_other = interned(group_with_hash(&other, &["t0718_x", "t0718_y"], hash));
    for (group, store, names) in [
        (&xy, c, ["t0718_x", "t0718_y"]),
        (&ab, c, ["t0718_a", "t0718_b"]),
        (&xy_other, &other, ["t0718_x", "t0718_y"]),
    ] {
        let expected: Vec<bela_core::Expr> = names.iter().map(|n| store.symbol(n)).collect();
        let symbols: Vec<bela_core::Expr> = group
            .symbol_items
            .iter()
            .map(|v| v.to_expr().expect("a symbol"))
            .collect();
        assert_eq!(symbols, expected);
    }
    // The same symbols in the same store still give the same group.
    for (group, store) in [(&xy, c), (&xy_other, &other)] {
        let again = interned(group_with_hash(store, &["t0718_x", "t0718_y"], hash));
        assert!(Arc::ptr_eq(group, &again));
    }
}

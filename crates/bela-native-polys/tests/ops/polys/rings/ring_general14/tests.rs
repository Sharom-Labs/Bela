use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, object::slot};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
    )
    .unwrap()
}
fn parent(c: &Ctx<'_>) -> Value {
    let this = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    for (name, value) in [
        (
            "symbols",
            Value::Tuple(vec![Value::Expr(c.core.symbol("x"))]),
        ),
        ("domain", Value::Domain(Dom::ZZ)),
        ("order", Value::Builtin("lex")),
        ("ngens", Value::int(1)),
        ("zero_monom", Value::Tuple(vec![Value::int(0)])),
        ("_hash", Value::int(17)),
    ] {
        attr::set(c, &this, name, value).unwrap();
    }
    this
}
#[test]
fn definition_field_mutations_are_reflected_in_independent_math_snapshots() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = parent(&c);
    let (first, false) = c.poly_ring(&parent).unwrap().unwrap() else {
        panic!("ring")
    };
    attr::set(&c, &parent, "domain", Value::Domain(Dom::QQ)).unwrap();
    let (second, false) = c.poly_ring(&parent).unwrap().unwrap() else {
        panic!("ring")
    };
    assert_eq!(first.dom, Dom::ZZ);
    assert_eq!(second.dom, Dom::QQ);
    assert_eq!(c.domain(&parent).unwrap(), Some(Dom::Poly(second)));
    assert!(crate::native_eq(
        &run(&c, &POLYRING_DUNDER_HASH, vec![parent]),
        &Value::int(17)
    ));
}
#[test]
fn general_elements_keep_the_general_parent_as_the_source_field() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = parent(&c);
    let element_class = &super::super::sparse_element_general14::CLASS;
    let element = Value::Shared(instance::new(element_class, element_class.identity()).object());
    run(
        &c,
        &super::super::sparse_element_general14::POLYELEMENT_DUNDER_INIT,
        vec![
            element.clone(),
            parent.clone(),
            Value::Dict(vec![(Value::Tuple(vec![Value::int(1)]), Value::int(6))]),
        ],
    );
    assert!(crate::native_eq(
        &run(
            &c,
            &POLYRING_IS_ELEMENT,
            vec![parent.clone(), element.clone()]
        ),
        &Value::Bool(true)
    ));
    let (_, Coef::Poly(first)) = crate::elements::element_of(&c, &element).unwrap().unwrap() else {
        panic!("snapshot")
    };
    attr::set(&c, &parent, "domain", Value::Domain(Dom::QQ)).unwrap();
    let (_, Coef::Poly(second)) = crate::elements::element_of(&c, &element).unwrap().unwrap()
    else {
        panic!("snapshot")
    };
    assert_eq!(first.ring.dom, Dom::ZZ);
    assert_eq!(second.ring.dom, Dom::QQ);
    assert!(
        c.host
            .same_object(&attr::get(&c, &element, "ring").unwrap(), &parent)
    );
    assert!(crate::native_eq(
        &slot::get_item(&c, &element, &Value::Tuple(vec![Value::int(1)])).unwrap(),
        &Value::int(6)
    ));
}
#[test]
fn basis_and_pickling_arguments_read_ordinary_fields() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = parent(&c);
    let args = run(&c, &POLYRING_DUNDER_GETNEWARGS, vec![parent.clone()]);
    assert!(matches!(args,Value::Tuple(ref values) if values.len()==3));
    attr::set(&c, &parent, "ngens", Value::int(2)).unwrap();
    let basis = run(&c, &POLYRING_MONOMIAL_BASIS, vec![parent, Value::int(-1)]);
    assert!(crate::native_eq(
        &basis,
        &Value::Tuple(vec![Value::int(0), Value::int(1)])
    ));
}
#[test]
fn equal_definitions_do_not_merge_distinct_general_owners() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let left = parent(&c);
    let right = parent(&c);
    assert!(!c.host.same_object(&left, &right));
    assert!(crate::native_eq(
        &run(&c, &POLYRING_DUNDER_EQ, vec![left.clone(), right.clone()]),
        &Value::Bool(true)
    ));
    attr::set(&c, &right, "domain", Value::Domain(Dom::QQ)).unwrap();
    assert!(crate::native_eq(
        &run(&c, &POLYRING_DUNDER_NE, vec![left, right]),
        &Value::Bool(true)
    ));
}
fn initialized_parent(c: &Ctx<'_>, dimensions: usize) -> Value {
    let owner = parent(c);
    attr::set(c, &owner, "ngens", Value::int(dimensions as i64)).unwrap();
    let powers = Value::Tuple(vec![Value::int(0); dimensions]);
    attr::set(c, &owner, "zero_monom", powers.clone()).unwrap();
    attr::set(
        c,
        &owner,
        "_one",
        Value::List(vec![Value::Tuple(vec![powers, Value::int(1)])]),
    )
    .unwrap();
    let class = &super::super::sparse_element_general14::CLASS;
    let prototype = base::construct(
        c,
        &Value::ClassIdentity(class.identity()),
        vec![owner.clone(), Value::Tuple(vec![])],
        vec![],
    )
    .unwrap();
    attr::set(c, &owner, "dtype", attr::get(c, &prototype, "new").unwrap()).unwrap();
    owner
}
#[test]
fn source_constants_and_terms_are_fresh_general_dict_owners() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let owner = initialized_parent(&c, 1);
    let first = attr::get(&c, &owner, "zero").unwrap();
    let second = attr::get(&c, &owner, "zero").unwrap();
    assert!(!c.host.same_object(&first, &second));
    assert!(
        c.host
            .same_object(&attr::get(&c, &first, "ring").unwrap(), &owner)
    );
    let one = attr::get(&c, &owner, "one").unwrap();
    assert_eq!(slot::len(&c, &one).unwrap(), 1);
    let term = run(
        &c,
        &POLYRING_TERM_NEW,
        vec![
            owner.clone(),
            Value::Tuple(vec![Value::int(4)]),
            Value::int(3),
        ],
    );
    assert_eq!(
        slot::get_item(&c, &term, &Value::Tuple(vec![Value::int(4)]))
            .unwrap()
            .py_repr()
            .unwrap(),
        "3"
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &term, "ring").unwrap(), &owner)
    );
    let zero = run(&c, &POLYRING_GROUND_NEW, vec![owner, Value::int(0)]);
    assert_eq!(slot::len(&c, &zero).unwrap(), 0);
}
#[test]
fn source_from_terms_overwrites_duplicates_and_discards_zero_coefficients() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let owner = initialized_parent(&c, 1);
    let pair = |m, coefficient| {
        Value::Tuple(vec![
            Value::Tuple(vec![Value::int(m)]),
            Value::int(coefficient),
        ])
    };
    let terms = crate::object::copy::adopt_snapshot(
        &c,
        Value::List(vec![pair(2, 1), pair(2, 3), pair(1, 0)]),
    )
    .unwrap();
    let result = run(&c, &POLYRING_FROM_TERMS, vec![owner.clone(), terms]);
    assert_eq!(
        slot::len(&c, &result).unwrap(),
        1,
        "{}",
        crate::object::repr::of(&c, &attr::call(&c, &result, "to_dict", vec![]).unwrap()).unwrap()
    );
    assert_eq!(
        slot::get_item(&c, &result, &Value::Tuple(vec![Value::int(2)]))
            .unwrap()
            .py_repr()
            .unwrap(),
        "3"
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &result, "ring").unwrap(), &owner)
    );
    // The source's new dictionaries are independent of constants and peers.
    assert_eq!(
        slot::len(&c, &attr::get(&c, &owner, "zero").unwrap()).unwrap(),
        0
    );
}
#[test]
fn source_generator_construction_uses_basis_and_fresh_dicts() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let owner = initialized_parent(&c, 2);
    let result = run(&c, &POLYRING_GENS, vec![owner.clone()]);
    let generators = iter::items(&c, &result).unwrap();
    assert_eq!(generators.len(), 2);
    assert!(!c.host.same_object(&generators[0], &generators[1]));
    for (index, element) in generators.iter().enumerate() {
        let key = Value::Tuple((0..2).map(|j| Value::int(i64::from(j == index))).collect());
        assert_eq!(
            slot::get_item(&c, element, &key)
                .unwrap()
                .py_repr()
                .unwrap(),
            "1"
        );
        assert!(
            c.host
                .same_object(&attr::get(&c, element, "ring").unwrap(), &owner)
        );
    }
    let empty = initialized_parent(&c, 0);
    assert_eq!(
        iter::items(&c, &run(&c, &POLYRING_GENS, vec![empty]))
            .unwrap()
            .len(),
        0
    );
}

use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{callable, list},
};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
fn empty() -> Value {
    Value::Shared(instance::new(&CLASS, CLASS.identity()).object())
}
fn function(op: &'static Op, captures: Value) -> Value {
    callable::function(callable::Function {
        op,
        captures,
        capture_names: &[],
        defaults: vec![],
        name: "probe",
        qualname: "probe",
        module: "source_probe",
    })
}
#[test]
fn default_raw_new_and_unary_plus_construct_distinct_general_owners() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let source = empty();
    let ring =
        bela_polys::rings::PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    run(
        &c,
        &FRACELEMENT_DUNDER_INIT,
        vec![
            source.clone(),
            Value::Ring(ring, true),
            Value::int(3),
            Value::int(5),
        ],
    )
    .unwrap();
    let plus = run(&c, &FRACELEMENT_DUNDER_POS, vec![source.clone()]).unwrap();
    let Value::Shared(original) = &source else {
        panic!("source owner")
    };
    let Value::Shared(copy) = &plus else {
        panic!("new owner")
    };
    assert_ne!(original.identity(), copy.identity());
    assert!(crate::native_eq(
        &attr::get(&c, &plus, "numer").unwrap(),
        &Value::int(3)
    ));
    assert!(crate::native_eq(
        &attr::get(&c, &plus, "denom").unwrap(),
        &Value::int(5)
    ));
    let raw = run(
        &c,
        &FRACELEMENT_RAW_NEW,
        vec![source, Value::int(7), Value::int(11)],
    )
    .unwrap();
    assert!(instance::of(&raw).is_some());
    assert!(crate::native_eq(
        &attr::get(&c, &raw, "numer").unwrap(),
        &Value::int(7)
    ));
    assert!(crate::native_eq(
        &attr::get(&c, &raw, "denom").unwrap(),
        &Value::int(11)
    ));
}
#[test]
fn to_poly_and_pickle_arguments_read_ordinary_live_fields() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    let numer = Value::Shared(list::new(vec![Value::int(3)]).object());
    attr::set(&c, &value, "field", Value::int(17)).unwrap();
    attr::set(&c, &value, "numer", numer.clone()).unwrap();
    attr::set(&c, &value, "denom", Value::int(1)).unwrap();
    let result = run(&c, &FRACELEMENT_TO_POLY, vec![value.clone()]).unwrap();
    assert_eq!(
        list::of(&result).unwrap().object().identity(),
        list::of(&numer).unwrap().object().identity()
    );
    let args = run(&c, &FRACELEMENT_DUNDER_GETNEWARGS, vec![value.clone()]).unwrap();
    assert!(
        matches!(args,Value::Tuple(ref args) if crate::native_eq(&args[0],&Value::int(17)) && crate::native_eq(&args[2],&Value::int(1)))
    );
    attr::set(&c, &value, "denom", Value::int(2)).unwrap();
    assert!(
        run(&c, &FRACELEMENT_TO_POLY, vec![value])
            .unwrap_err()
            .to_string()
            .contains("f.denom should be 1")
    );
}
#[test]
fn copy_calls_live_raw_new_with_independent_shallow_component_copies() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    static PAIR: Op = Op::function(
        "pair",
        "sympy_bela._probes.fraction_pair",
        &[
            pos("captures", Ty::Any),
            pos("numer", Ty::Any),
            pos("denom", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), a.value(2)])),
    );
    attr::set(&c, &value, "raw_new", function(&PAIR, Value::None)).unwrap();
    let numer = Value::Shared(list::new(vec![Value::int(3)]).object());
    let denom = Value::Shared(list::new(vec![Value::int(5)]).object());
    attr::set(&c, &value, "numer", numer.clone()).unwrap();
    attr::set(&c, &value, "denom", denom.clone()).unwrap();
    let Value::Tuple(copy) = run(&c, &FRACELEMENT_COPY, vec![value]).unwrap() else {
        panic!("raw_new result")
    };
    assert_eq!(copy.len(), 2);
    for (copy, original) in copy.iter().zip([numer, denom]) {
        let copy = list::of(copy).unwrap();
        let original = list::of(&original).unwrap();
        assert_ne!(copy.object().identity(), original.object().identity());
        assert!(crate::native_eq(
            &Value::List(list::items(&copy).unwrap()),
            &Value::List(list::items(&original).unwrap())
        ));
    }
}
#[test]
fn new_calls_the_live_numerator_cancel_and_raw_new() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    let numer = Value::Shared(
        instance::new(
            &super::super::sparse_element_general14::CLASS,
            super::super::sparse_element_general14::CLASS.identity(),
        )
        .object(),
    );
    static CANCEL: Op = Op::function(
        "cancel",
        "sympy_bela._probes.fraction_cancel",
        &[pos("captures", Ty::Any), pos("denom", Ty::Any)],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(0), a.value(1)])),
    );
    static RAW: Op = Op::function(
        "raw",
        "sympy_bela._probes.fraction_raw",
        &[
            pos("captures", Ty::Any),
            pos("numer", Ty::Any),
            pos("denom", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), a.value(2)])),
    );
    attr::set(&c, &numer, "cancel", function(&CANCEL, Value::int(7))).unwrap();
    attr::set(&c, &value, "raw_new", function(&RAW, Value::None)).unwrap();
    let result = run(&c, &FRACELEMENT_NEW, vec![value, numer, Value::int(11)]).unwrap();
    assert!(crate::native_eq(
        &result,
        &Value::Tuple(vec![Value::int(7), Value::int(11)])
    ));
}
#[test]
fn source_hash_caches_in_the_instance_dictionary() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    for (name, number) in [("field", 2), ("numer", 3), ("denom", 5)] {
        attr::set(&c, &value, name, Value::int(number)).unwrap();
    }
    let hash = run(&c, &FRACELEMENT_DUNDER_HASH, vec![value.clone()]).unwrap();
    assert!(crate::native_eq(
        &hash,
        &Value::int(
            crate::object::key::hash(&Value::Tuple(vec![
                Value::int(2),
                Value::int(3),
                Value::int(5)
            ]))
            .unwrap()
        )
    ));
    attr::set(&c, &value, "numer", Value::int(11)).unwrap();
    assert!(crate::native_eq(
        &run(&c, &FRACELEMENT_DUNDER_HASH, vec![value.clone()]).unwrap(),
        &hash
    ));
    attr::set(&c, &value, "_hash", Value::None).unwrap();
    assert!(!crate::native_eq(
        &run(&c, &FRACELEMENT_DUNDER_HASH, vec![value.clone()]).unwrap(),
        &hash
    ));
    attr::set(&c, &value, "_hash", Value::str("caller cache")).unwrap();
    assert!(crate::native_eq(
        &run(&c, &FRACELEMENT_DUNDER_HASH, vec![value]).unwrap(),
        &Value::str("caller cache")
    ));
}
static SCORE: Op = Op::function(
    "score",
    "sympy_bela._probes.fraction_score",
    &[pos("captures", Ty::Any)],
    Ty::Any,
    |_, a| Ok(a.value(0)),
);
static IS_ELEMENT: Op = Op::function(
    "is_element",
    "sympy_bela._probes.fraction_is_element",
    &[pos("captures", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |_, a| Ok(a.value(0)),
);
fn scored(c: &Ctx<'_>, score: i64) -> Value {
    let part = empty();
    attr::set(c, &part, "sort_key", function(&SCORE, Value::int(score))).unwrap();
    part
}
fn ordered(c: &Ctx<'_>, numer: i64, denom: i64) -> Value {
    let value = empty();
    let field = empty();
    attr::set(
        c,
        &field,
        "is_element",
        function(&IS_ELEMENT, Value::Bool(true)),
    )
    .unwrap();
    attr::set(c, &value, "field", field).unwrap();
    attr::set(c, &value, "numer", scored(c, numer)).unwrap();
    attr::set(c, &value, "denom", scored(c, denom)).unwrap();
    value
}
#[test]
fn comparisons_use_denominator_first_keys_and_live_cmp_callable() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let left = ordered(&c, 99, 2);
    let right = ordered(&c, 1, 3);
    assert!(crate::native_eq(
        &run(&c, &FRACELEMENT_SORT_KEY, vec![left.clone()]).unwrap(),
        &Value::Tuple(vec![Value::int(2), Value::int(99)])
    ));
    for (operation, expected) in [
        (&FRACELEMENT_DUNDER_LT, true),
        (&FRACELEMENT_DUNDER_LE, true),
        (&FRACELEMENT_DUNDER_GT, false),
        (&FRACELEMENT_DUNDER_GE, false),
    ] {
        assert!(crate::native_eq(
            &run(&c, operation, vec![left.clone(), right.clone()]).unwrap(),
            &Value::Bool(expected)
        ));
    }
    static COMPARE: Op = Op::function(
        "compare",
        "sympy_bela._probes.fraction_compare",
        &[
            pos("captures", Ty::Any),
            pos("a", Ty::Any),
            pos("b", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), a.value(2)])),
    );
    let answer = run(
        &c,
        &FRACELEMENT_CMP,
        vec![left, right, function(&COMPARE, Value::None)],
    )
    .unwrap();
    assert!(crate::native_eq(
        &answer,
        &Value::Tuple(vec![
            Value::Tuple(vec![Value::int(2), Value::int(99)]),
            Value::Tuple(vec![Value::int(3), Value::int(1)])
        ])
    ));
}
#[test]
fn comparison_rejects_other_fields_without_reading_sort_keys() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    let field = empty();
    attr::set(
        &c,
        &field,
        "is_element",
        function(&IS_ELEMENT, Value::Bool(false)),
    )
    .unwrap();
    attr::set(&c, &value, "field", field).unwrap();
    assert!(matches!(
        run(
            &c,
            &FRACELEMENT_CMP,
            vec![value, Value::int(3), Value::None]
        )
        .unwrap(),
        Value::NotImplemented
    ));
}
#[test]
fn boolean_reads_current_numerator_without_coefficient_conversion() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = empty();
    attr::set(
        &c,
        &value,
        "numer",
        Value::Shared(list::new(vec![]).object()),
    )
    .unwrap();
    assert!(crate::native_eq(
        &run(&c, &FRACELEMENT_DUNDER_BOOL, vec![value.clone()]).unwrap(),
        &Value::Bool(false)
    ));
    attr::set(&c, &value, "numer", Value::int(7)).unwrap();
    assert!(crate::native_eq(
        &run(&c, &FRACELEMENT_DUNDER_BOOL, vec![value]).unwrap(),
        &Value::Bool(true)
    ));
}

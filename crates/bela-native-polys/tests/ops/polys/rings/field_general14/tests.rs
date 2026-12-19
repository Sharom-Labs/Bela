use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{iter, slot},
};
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
fn owner(class: &'static ClassSpec) -> Value {
    Value::Shared(instance::new(class, class.identity()).object())
}
fn graph(c: &Ctx<'_>) -> (Value, Value, Value, Value, Value) {
    let ring = owner(&super::super::ring_general14::CLASS);
    let field = owner(&CLASS);
    for object in [&ring, &field] {
        for (name, value) in [
            (
                "symbols",
                Value::Tuple(vec![Value::Expr(c.core.symbol("x"))]),
            ),
            ("domain", Value::Domain(Dom::ZZ)),
            ("order", Value::Builtin("lex")),
            ("ngens", Value::int(1)),
            ("_hash", Value::int(17)),
        ] {
            attr::set(c, object, name, value).unwrap();
        }
    }
    attr::set(c, &ring, "zero_monom", Value::Tuple(vec![Value::int(0)])).unwrap();
    attr::set(c, &field, "ring", ring.clone()).unwrap();
    let poly = &super::super::sparse_element_general14::CLASS;
    let numer = owner(poly);
    let denom = owner(poly);
    for (p, exponent, coefficient) in [(&numer, 1, 6), (&denom, 0, 2)] {
        run(
            c,
            &super::super::sparse_element_general14::POLYELEMENT_DUNDER_INIT,
            vec![
                p.clone(),
                ring.clone(),
                Value::Dict(vec![(
                    Value::Tuple(vec![Value::int(exponent)]),
                    Value::int(coefficient),
                )]),
            ],
        );
    }
    let fraction = owner(&super::super::fraction_element_general14::CLASS);
    run(
        c,
        &super::super::fraction_element_general14::FRACELEMENT_DUNDER_INIT,
        vec![
            fraction.clone(),
            field.clone(),
            numer.clone(),
            denom.clone(),
        ],
    );
    (ring, field, numer, denom, fraction)
}
#[test]
fn all_four_source_owners_share_only_the_ordinary_source_graph() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let (ring, field, numer, denom, fraction) = graph(&c);
    for owner in [&ring, &field, &numer, &denom, &fraction] {
        assert!(instance::of(owner).is_some());
    }
    assert!(
        c.host
            .same_object(&run(&c, &FRACFIELD_TO_RING, vec![field.clone()]), &ring)
    );
    assert!(crate::native_eq(
        &run(
            &c,
            &FRACFIELD_IS_ELEMENT,
            vec![field.clone(), fraction.clone()]
        ),
        &Value::Bool(true)
    ));
    let (_, Coef::Frac(first)) = crate::elements::element_of(&c, &fraction).unwrap().unwrap()
    else {
        panic!("fraction snapshot")
    };
    assert_eq!(first.numer.terms.get(&vec![1]), Some(&Coef::Int(6.into())));
    assert_eq!(first.denom.terms.get(&vec![0]), Some(&Coef::Int(2.into())));
    slot::set_item(&c, &denom, Value::Tuple(vec![Value::int(0)]), Value::int(3)).unwrap();
    let (_, Coef::Frac(second)) = crate::elements::element_of(&c, &fraction).unwrap().unwrap()
    else {
        panic!("fresh snapshot")
    };
    assert_eq!(second.denom.terms.get(&vec![0]), Some(&Coef::Int(3.into())));
    assert_eq!(first.denom.terms.get(&vec![0]), Some(&Coef::Int(2.into())));
    assert!(
        c.host
            .same_object(&attr::get(&c, &fraction, "numer").unwrap(), &numer)
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &fraction, "denom").unwrap(), &denom)
    );
}
#[test]
fn source_polynomial_equality_precedes_the_builtin_part_inside_tuples() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let (_, _, numer, denom, fraction) = graph(&c);
    assert!(crate::object::compare::equal(&c, &denom, &Value::int(2)).unwrap());
    assert!(
        crate::object::compare::equal(
            &c,
            &Value::Tuple(vec![denom.clone()]),
            &Value::Tuple(vec![Value::int(2)])
        )
        .unwrap()
    );
    let plain = crate::object::copy::adopt_snapshot(
        &c,
        Value::Dict(vec![(Value::Tuple(vec![Value::int(0)]), Value::int(2))]),
    )
    .unwrap();
    assert!(!crate::object::compare::equal(&c, &denom, &plain).unwrap());
    let explicit = crate::object::base::call_on_class(
        &c,
        crate::object::base::Base::Named("builtins", "dict"),
        "__eq__",
        vec![denom.clone(), plain],
        vec![],
    )
    .unwrap();
    assert!(crate::native_eq(&explicit, &Value::Bool(true)));
    let unrelated = crate::object::base::call_on_class(
        &c,
        crate::object::base::Base::Named("builtins", "dict"),
        "__eq__",
        vec![denom.clone(), Value::int(2)],
        vec![],
    )
    .unwrap();
    assert!(matches!(unrelated, Value::NotImplemented));
    slot::set_item(&c, &denom, Value::Tuple(vec![Value::int(0)]), Value::int(1)).unwrap();
    let polynomial = run(
        &c,
        &super::super::fraction_element_general14::FRACELEMENT_TO_POLY,
        vec![fraction],
    );
    assert!(c.host.same_object(&polynomial, &numer));
}
#[test]
fn field_equality_and_domain_projection_use_live_definition_fields() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let (_, left, _, _, _) = graph(&c);
    let (_, right, _, _, _) = graph(&c);
    assert!(crate::native_eq(
        &run(&c, &FRACFIELD_DUNDER_EQ, vec![left.clone(), right.clone()]),
        &Value::Bool(true)
    ));
    attr::set(&c, &right, "domain", Value::Domain(Dom::QQ)).unwrap();
    assert!(crate::native_eq(
        &run(&c, &FRACFIELD_DUNDER_NE, vec![left, right.clone()]),
        &Value::Bool(true)
    ));
    assert!(matches!(c.domain(&right).unwrap(),Some(Dom::Frac(ref ring)) if ring.dom==Dom::QQ));
    let args = run(&c, &FRACFIELD_DUNDER_GETNEWARGS, vec![right]);
    assert_eq!(iter::items(&c, &args).unwrap().len(), 3);
}
#[test]
fn ring_shaped_attributes_do_not_select_a_mathematical_parent_profile() {
    let c = Ctx::new(Context::global(), &NativeHost);
    static OTHER: ClassSpec = ClassSpec {
        key: "source_probe.NotAField14",
        name: "NotAField14",
        module: "source_probe",
        properties: &[],
        methods: &[],
    };
    let fake = owner(&OTHER);
    for (name, value) in [
        (
            "symbols",
            Value::Tuple(vec![Value::Expr(c.core.symbol("x"))]),
        ),
        ("domain", Value::Domain(Dom::ZZ)),
        ("order", Value::Builtin("lex")),
    ] {
        attr::set(&c, &fake, name, value).unwrap();
    }
    assert!(c.poly_ring(&fake).unwrap().is_none());
}

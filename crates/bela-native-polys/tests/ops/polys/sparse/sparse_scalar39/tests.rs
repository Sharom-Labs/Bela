use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{instance, slot},
};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
fn owner(c: &Ctx<'_>, coefficients: &[i64]) -> Value {
    let parent = &super::super::agca_hom_object27::BASE_CLASS;
    let ring = Value::Shared(instance::new(parent, parent.identity()).object());
    attr::set(c, &ring, "domain", Value::Domain(Dom::ZZ)).unwrap();
    let class = &super::super::sparse_element_general14::CLASS;
    let owner = Value::Shared(instance::new(class, class.identity()).object());
    attr::set(c, &owner, "ring", ring).unwrap();
    for (i, &coefficient) in coefficients.iter().enumerate() {
        slot::set_item(
            c,
            &owner,
            Value::Tuple(vec![Value::int(i as i64)]),
            Value::int(coefficient),
        )
        .unwrap();
    }
    owner
}
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
    )
    .unwrap()
}
#[test]
fn native_scalar_summaries_of_general_dictionary_owner() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let f = owner(&c, &[4, 7]);
    for (op, expected) in [
        (&POLYELEMENT_CONTENT, "1"),
        (&POLYELEMENT_MAX_NORM, "7"),
        (&POLYELEMENT_L1_NORM, "11"),
    ] {
        let result = run(&c, op, vec![f.clone()]);
        assert_eq!(c.host.format_object(&result).unwrap(), expected);
    }
}
#[test]
fn mathematical_carriers_expose_constructor_leading_order() {
    use bela_polys::{
        domain::Coef,
        orderings::MonomialOrder,
        rings::{PolyRing, SPoly},
    };
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let symbols = vec![
        c.core.expr_gen(&c.core.symbol("x")),
        c.core.expr_gen(&c.core.symbol("y")),
    ];
    for (order, expected) in [
        (MonomialOrder::Lex, "-1"),
        (MonomialOrder::Grlex, "1"),
        (MonomialOrder::Grevlex, "1"),
    ] {
        let ring = PolyRing::with_order(symbols.clone(), Dom::ZZ, order);
        let polynomial = SPoly::from_terms(
            &ring,
            [
                (vec![2, 0], Coef::Int((-2).into())),
                (vec![0, 3], Coef::Int(3.into())),
            ],
        );
        let value = Value::element(
            &Dom::Poly(ring),
            Coef::Poly(std::sync::Arc::new(polynomial)),
        );
        let result = run(&c, &POLYELEMENT_CANONICAL_UNIT, vec![value]);
        assert_eq!(c.host.format_object(&result).unwrap(), expected);
    }
}
#[test]
fn native_empty_norm_never_calls_none() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let f = owner(&c, &[]);
    let result = run(&c, &POLYELEMENT_NORM, vec![f, Value::None]);
    assert_eq!(c.host.format_object(&result).unwrap(), "0");
}

use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, object::slot};
use std::{collections::BTreeMap, sync::Arc};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly},
};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[test]
fn staged_denominator_protocol_returns_an_independent_source_owner() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::QQ);
    let polynomial = SPoly {
        ring: ring.clone(),
        terms: BTreeMap::from([
            (
                vec![1],
                Coef::Rat(num_rational::BigRational::new(1.into(), 2.into())),
            ),
            (
                vec![0],
                Coef::Rat(num_rational::BigRational::new(1.into(), 3.into())),
            ),
        ])
        .into(),
    };
    let value = Value::element(&Dom::Poly(ring), Coef::Poly(Arc::new(polynomial)));
    let owner = super::super::sparse_element_general14::source_owner(&c, value).unwrap();
    let op = &super::super::sparse_checks38::POLYELEMENT_CLEAR_DENOMS;
    let result = op
        .run(
            &c,
            &crate::bind(op, vec![owner.clone()], Vec::<(String, Value)>::new()).unwrap(),
        )
        .unwrap();
    assert_eq!(c.host.repr(&result).unwrap(), "(6, 3*x + 2)");
    let Value::Tuple(result) = result else {
        panic!("source tuple");
    };
    assert!(!c.host.same_object(&owner, &result[1]));
    assert!(crate::object::instance::of(&result[1]).is_some());
}

#[test]
fn printable_reads_the_general_owners_current_dictionary() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let polynomial = SPoly {
        ring: ring.clone(),
        terms: BTreeMap::from([
            (vec![1], Coef::Int(3.into())),
            (vec![0], Coef::Int(2.into())),
        ])
        .into(),
    };
    let value = Value::element(&Dom::Poly(ring), Coef::Poly(Arc::new(polynomial)));
    let owner = super::super::sparse_element_general14::source_owner(&c, value).unwrap();
    assert_eq!(c.host.repr(&owner).unwrap(), "3*x + 2");
    slot::set_item(&c, &owner, Value::Tuple(vec![Value::int(0)]), Value::int(7)).unwrap();
    assert_eq!(c.host.repr(&owner).unwrap(), "3*x + 7");
}

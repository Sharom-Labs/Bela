use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::instance;
use crate::{NativeHost, bind};
use std::sync::Arc;
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly},
};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_remainder_aliases_strip_zero_in_general_output() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let p = SPoly::from_terms(
        &ring,
        vec![
            (vec![1], Coef::Int(7.into())),
            (vec![0], Coef::Int(6.into())),
        ],
    );
    let value = Value::element(&Dom::Poly(ring), Coef::Poly(Arc::new(p)));
    for op in [&POLYELEMENT_TRUNC_GROUND, &POLYELEMENT_REM_GROUND] {
        let args = bind(
            op,
            vec![value.clone(), Value::int(3)],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        let result = op.run(&c, &args).unwrap();
        assert!(instance::of(&result).is_some());
        let (_, Coef::Poly(output)) = super::super::sparse_element_general14::snapshot(&c, &result)
            .unwrap()
            .unwrap()
        else {
            panic!("general output")
        };
        assert_eq!(output.terms.len(), 1);
        assert_eq!(output.terms.get(&vec![1]), Some(&Coef::Int(1.into())));
    }
    let args = bind(
        &POLYELEMENT_STRIP_ZERO,
        vec![value],
        Vec::<(String, Value)>::new(),
    )
    .unwrap();
    assert!(POLYELEMENT_STRIP_ZERO.run(&c, &args).unwrap().is_none());
}

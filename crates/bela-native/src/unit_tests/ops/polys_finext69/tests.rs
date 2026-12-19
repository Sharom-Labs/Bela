use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_finite_element_fields_feed_shared_conversions() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let domain = Dom::FinExt(std::sync::Arc::new(bela_polys::finext::FinExtDom {
        modulus: vec![
            Coef::Int(1.into()),
            Coef::Int(0.into()),
            Coef::Int((-2).into()),
        ],
        dom: Dom::ZZ,
        symbol: c.core.expr_gen(&c.core.symbol("x")),
        mod_str: "x**2 - 2".into(),
    }));
    let element = Value::element(&domain, bela_polys::finext::ext(vec![Coef::Int(3.into())]));
    let call = |op: &'static Op, args| {
        op.run(
            &c,
            &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
        )
        .unwrap()
    };
    assert!(
        matches!(bela_native_polys::models::transport::domain(&call(&EXTENSIONELEMENT_PARENT, vec![element.clone()])), Some(d) if *d == domain)
    );
    assert_eq!(
        c.host
            .to_str(&call(&EXTENSIONELEMENT_TO_GROUND, vec![element.clone()]))
            .unwrap(),
        "3"
    );
    assert_eq!(
        c.host
            .to_str(&call(
                &MONOGENICFINITEEXTENSION_TO_SYMPY,
                vec![Value::Domain(domain), element]
            ))
            .unwrap(),
        "3"
    );
}

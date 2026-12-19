use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
fn run(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, values, Vec::<(String, Value)>::new()).unwrap(),
    )
    .unwrap()
}
#[test]
fn standalone_read_protocols_on_real_mathematical_elements() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let extension = Dom::FinExt(Arc::new(bela_polys::finext::FinExtDom {
        modulus: vec![
            Coef::Int(1.into()),
            Coef::Int(0.into()),
            Coef::Int(1.into()),
        ],
        dom: Dom::ZZ,
        symbol: c.core.expr_gen(&c.core.symbol("x")),
        mod_str: "x**2 + 1".into(),
    }));
    let element = || {
        Value::element(
            &extension,
            bela_polys::finext::ext(vec![Coef::Int(1.into()), Coef::Int(0.into())]),
        )
    };
    let f = element();
    assert!(c.truthy(&run(&c, &BOOL, vec![f.clone()])).unwrap());
    assert!(c.truthy(&run(&c, &EQ, vec![f.clone(), element()])).unwrap());
    assert!(!c.truthy(&run(&c, &NE, vec![f.clone(), element()])).unwrap());
    let rep = run(&c, &GET_REP, vec![f.clone(), element()]);
    assert!(bela_native_polys::models::transport::dense_polynomial(&rep).is_some());
    assert_eq!(c.host.to_str(&run(&c, &STR, vec![f.clone()])).unwrap(), "x");
    assert_eq!(c.host.to_str(&run(&c, &REPR, vec![f])).unwrap(), "x");
}

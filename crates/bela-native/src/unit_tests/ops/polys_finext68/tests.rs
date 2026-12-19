use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_finite_extension_delegates_to_its_ground_domain() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let extension = bela_polys::finext::FinExtDom {
        modulus: vec![
            Coef::Int(1.into()),
            Coef::Int(0.into()),
            Coef::Int((-2).into()),
        ],
        dom: Dom::ZZ,
        symbol: c.core.expr_gen(&c.core.symbol("x")),
        mod_str: "x**2 - 2".into(),
    };
    let value = Value::Domain(Dom::FinExt(std::sync::Arc::new(extension)));
    let op = &MONOGENICFINITEEXTENSION_CHARACTERISTIC;
    let args = crate::bind(op, vec![value], Vec::<(String, Value)>::new()).unwrap();
    assert_eq!(c.host.to_str(&op.run(&c, &args).unwrap()).unwrap(), "0");
}

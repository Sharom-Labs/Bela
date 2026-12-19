use super::*;
use crate::Host;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_extension_ring_uses_old_polynomial_carrier() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let extension = std::sync::Arc::new(bela_polys::finext::FinExtDom {
        modulus: vec![
            Coef::Int(1.into()),
            Coef::Int(0.into()),
            Coef::Int((-2).into()),
        ],
        dom: Dom::ZZ,
        symbol: c.core.expr_gen(&c.core.symbol("x")),
        mod_str: "x**2 - 2".into(),
    });
    let ring = crate::NativeHost
        .borrow_attr(&Value::Domain(Dom::FinExt(extension)), "ring")
        .unwrap();
    assert!(
        matches!(bela_native_polys::models::transport::domain(&ring), Some(d) if matches!(d.agca(), Some(bela_polys::agca::AgcaRing::Global(_))))
    );
}
#[test]
fn native_conversion_uses_general_rep_and_ring_fields() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let class = &super::super::agca_ideal13::CLASS;
    let element = Value::Shared(crate::object::instance::new(class, class.identity()).object());
    let extension = Value::Shared(crate::object::instance::new(class, class.identity()).object());
    attr::set(&c, &element, "rep", Value::int(3)).unwrap();
    attr::set(&c, &extension, "ring", Value::Domain(Dom::ZZ)).unwrap();
    let op = &DOMAIN_FROM_MONOGENICFINITEEXTENSION;
    let result = op
        .run(
            &c,
            &crate::bind(
                op,
                vec![Value::Domain(Dom::QQ), element, extension],
                Vec::<(String, Value)>::new(),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(c.host.to_str(&result).unwrap(), "3");
}

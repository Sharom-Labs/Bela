use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[test]
fn native_subscription_expands_builtin_symbol_sequences() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let x = Value::Expr(c.core.symbol("x"));
    let y = Value::Expr(c.core.symbol("y"));
    for symbols in [
        Value::Tuple(vec![x.clone(), y.clone()]),
        Value::List(vec![x, y]),
    ] {
        assert!(attr::has(&c, &symbols, "__iter__").unwrap());
        let args = crate::bind(
            &DOMAIN_DUNDER_GETITEM,
            vec![Value::Domain(bela_polys::domain::Dom::QQ), symbols],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        let ring = DOMAIN_DUNDER_GETITEM.run(&c, &args).unwrap();
        assert_eq!(c.host.to_str(&ring).unwrap(), "QQ[x,y]");
    }
    assert!(!attr::has(&c, &Value::int(1), "__iter__").unwrap());
}

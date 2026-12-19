use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[test]
fn native_leaf_and_unbound_protocols() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let run = |op: &'static Op, args| {
        op.run(
            &c,
            &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
        )
        .unwrap()
    };
    assert!(matches!(run(&DOMAIN_DUNDER_REPR, vec![Value::int(5)]), Value::Str(s) if &*s == "5"));
    assert!(matches!(
        run(&DOMAIN_DUNDER_NE, vec![Value::int(1), Value::int(1)]),
        Value::Bool(false)
    ));
    let value = run(
        &DOMAIN_N,
        vec![Value::Domain(bela_polys::domain::Dom::ZZ), Value::int(3)],
    );
    assert_eq!(c.host.to_str(&value).unwrap(), "3.00000000000000");
}

use super::*;
use crate::{Ctx, NativeHost};

#[test]
fn arbitrary_native_owner_keeps_live_shape() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let spec = &super::super::hyper_operator10::CLASS;
    let owner =
        base::construct(&c, &Value::ClassIdentity(spec.identity()), vec![], vec![]).unwrap();
    let run = || {
        let args = crate::bind::<String>(&TENSORPRODUCT_RANK, vec![owner.clone()], vec![]).unwrap();
        TENSORPRODUCT_RANK.run(&c, &args)
    };
    attr::set(&c, &owner, "shape", Value::Tuple(vec![])).unwrap();
    assert!(matches!(run().unwrap(), Value::Int(n) if n == bela_core::Integer::from(0_i64)));
    attr::set(
        &c,
        &owner,
        "shape",
        Value::Tuple(vec![Value::int(2), Value::int(3)]),
    )
    .unwrap();
    assert!(matches!(run().unwrap(), Value::Int(n) if n == bela_core::Integer::from(2_i64)));
    attr::set(&c, &owner, "shape", Value::None).unwrap();
    assert!(run().is_err());
}

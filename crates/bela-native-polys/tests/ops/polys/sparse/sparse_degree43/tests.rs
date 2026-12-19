use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, object::instance};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_general_owner_degrees_and_zero() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = bela_polys::rings::PolyRing::new(
        vec![c.core.expr_gen(&c.core.symbol("x"))],
        bela_polys::domain::Dom::ZZ,
    );
    let class = &super::super::sparse_element_general14::CLASS;
    let f = Value::Shared(instance::new(class, class.identity()).object());
    attr::set(&c, &f, "ring", Value::Ring(ring, false)).unwrap();
    let run = |op: &'static Op| {
        op.run(
            &c,
            &crate::bind(op, vec![f.clone()], Vec::<(String, Value)>::new()).unwrap(),
        )
        .unwrap()
    };
    assert!(matches!(run(&POLYELEMENT_DEGREE), Value::Float(n) if n == f64::NEG_INFINITY));
    for power in [1, 3] {
        slot::set_item(&c, &f, Value::Tuple(vec![Value::int(power)]), Value::int(1)).unwrap();
    }
    assert!(crate::native_eq(&run(&POLYELEMENT_DEGREE), &Value::int(3)));
    assert!(crate::native_eq(
        &run(&POLYELEMENT_TAIL_DEGREE),
        &Value::int(1)
    ));
}

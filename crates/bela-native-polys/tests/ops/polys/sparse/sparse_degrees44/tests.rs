use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{instance, slot},
};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn all_variable_degrees_use_general_owner() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring = bela_polys::rings::PolyRing::new(
        vec![
            c.core.expr_gen(&c.core.symbol("x")),
            c.core.expr_gen(&c.core.symbol("y")),
        ],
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
    let Value::Tuple(zero) = run(&POLYELEMENT_DEGREES) else {
        panic!("tuple")
    };
    assert_eq!(zero.len(), 2);
    assert!(
        zero.iter()
            .all(|v| matches!(v, Value::Float(n) if *n == f64::NEG_INFINITY))
    );
    for (x, y) in [(3, 1), (1, 2)] {
        slot::set_item(
            &c,
            &f,
            Value::Tuple(vec![Value::int(x), Value::int(y)]),
            Value::int(1),
        )
        .unwrap();
    }
    assert!(crate::native_eq(
        &run(&POLYELEMENT_DEGREES),
        &Value::Tuple(vec![Value::int(3), Value::int(2)])
    ));
    assert!(crate::native_eq(
        &run(&POLYELEMENT_TAIL_DEGREES),
        &Value::Tuple(vec![Value::int(1), Value::int(1)])
    ));
}

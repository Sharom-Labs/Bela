use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, bind::bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn invoke(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Value {
    op.run(c, &bind::<String>(op, values, vec![]).unwrap())
        .unwrap()
}

#[test]
fn native_dense_iterators_retain_stored_values() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let dense = base::construct(
        &c,
        &Value::ClassIdentity(super::super::ddm_object10::CLASS.identity()),
        vec![
            fresh(vec![fresh(vec![Value::int(0), Value::int(2)])]),
            Value::Tuple(vec![Value::int(1), Value::int(2)]),
            Value::Domain(bela_polys::domain::Dom::ZZ),
        ],
        vec![],
    )
    .unwrap();
    let values = invoke(&c, &DDM_ITER_VALUES, vec![dense.clone()]);
    let values = iter::items(&c, &values).unwrap();
    assert!(crate::native_eq(
        &Value::Tuple(values),
        &Value::Tuple(vec![Value::int(2)])
    ));
    let flat = invoke(&c, &DDM_FLATITER, vec![dense]);
    let values = iter::items(&c, &flat).unwrap();
    assert!(crate::native_eq(
        &Value::Tuple(values),
        &Value::Tuple(vec![Value::int(0), Value::int(2)])
    ));
}

#[test]
fn native_slice_selection_handles_negative_steps_and_large_bounds() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let selected = selection(
        &c,
        DENSE,
        Value::int(5),
        Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::None,
            step: Value::int(-2),
            original: None,
        })),
    )
    .unwrap();
    assert_eq!(selected.len, BigInt::from(3));
    assert_eq!(selected.position(BigInt::from(4)), Some(BigInt::from(0)));
    assert_eq!(selected.position(BigInt::from(2)), Some(BigInt::from(1)));
    assert_eq!(selected.position(BigInt::from(3)), None);
}

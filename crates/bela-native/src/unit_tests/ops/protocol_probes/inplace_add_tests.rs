use super::*;
#[test]
fn native_numeric_fallback_is_unchanged() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let a = crate::bind(
        &PROBE_INPLACE_ADD,
        vec![Value::int(123), Value::int(456)],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    assert_eq!(
        PROBE_INPLACE_ADD.run(&c, &a).unwrap().py_repr().unwrap(),
        "579"
    );
}

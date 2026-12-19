// native-module: skip
use super::*;
#[test]
fn cached_parameter_stays_in_its_context() {
    let a = bela_core::Context::new();
    let b = bela_core::Context::new();
    let host = crate::NativeHost;
    let ca = Ctx::new(&a, &host);
    let cb = Ctx::new(&b, &host);
    let x = integer_t(&ca).unwrap();
    let y = integer_t(&cb).unwrap();
    assert!(a.owns(&x));
    assert!(b.owns(&y));
    assert!(!a.owns(&y));
    assert!(a.owns(&integer_t(&ca).unwrap()));
}

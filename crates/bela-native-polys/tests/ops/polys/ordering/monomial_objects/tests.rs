use super::*;
use crate::Host;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
fn invoke(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    let args = crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap();
    op.run(c, &args).unwrap()
}
#[test]
fn native_containers_constructor_identity_and_live_slots() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let value = invoke(
        &c,
        &NEW,
        vec![Value::Tuple(vec![Value::int(3), Value::int(4)])],
    );
    assert_eq!(crate::NativeHost.sequence_len(&value).unwrap(), 2);
    assert!(crate::NativeHost.truthy(&value).unwrap());
    let cloned = invoke(&c, &NEW, vec![value.clone()]);
    assert_eq!(value.py_repr().unwrap(), cloned.py_repr().unwrap());
    let class = Identity::new(
        std::sync::Arc::new(crate::class_identity::OwnedMetadata {
            info: crate::class_identity::Info {
                name: "NativeMonomial".into(),
                module: "test".into(),
                qualname: "NativeMonomial".into(),
            },
            bases: vec![],
        }),
        crate::class_identity::Constructor::Native(construct),
    );
    receiver(&c, &value).unwrap().lock().unwrap().class = Some(class.clone());
    let gcd = invoke(
        &c,
        &GCD,
        vec![value.clone(), Value::Tuple(vec![Value::int(2)])],
    );
    let result = snapshot(&receiver(&c, &gcd).unwrap()).unwrap();
    assert!(Identity::same(result.class.as_ref().unwrap(), &class));
    assert_eq!(gcd.py_repr().unwrap(), "NativeMonomial((2,))");
    invoke(
        &c,
        &SET,
        vec![value.clone(), Value::str("exponents"), Value::Tuple(vec![])],
    );
    assert!(!crate::NativeHost.truthy(&value).unwrap());
}

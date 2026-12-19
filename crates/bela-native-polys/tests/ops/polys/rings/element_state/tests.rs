use super::*;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
struct Parent {
    element: Shared<Storage>,
}
#[test]
fn native_boolean_protocol_reads_live_coefficients() {
    use crate::Host;
    let data = storage(Dom::ZZ, Coef::Int(0.into()));
    let parent = Shared::new("Parent", ());
    let value = value(&data, &parent.object()).unwrap();
    assert!(!crate::NativeHost.truthy(&value).unwrap());
    update(&data, |coefficient| *coefficient = Coef::Int(3.into())).unwrap();
    assert!(crate::NativeHost.truthy(&value).unwrap());
}
#[test]
fn aliases_snapshots_copies_and_lifetime() {
    let data = storage(Dom::ZZ, Coef::Int(3.into()));
    let parent = Shared::new(
        "Parent",
        Parent {
            element: data.clone(),
        },
    );
    let weak_parent = parent.object().downgrade();
    let weak_storage = data.object().downgrade();
    let first = own(&data, &parent.object()).unwrap();
    let second = own(&data, &parent.object()).unwrap();
    assert!(first.object().is(&second.object()));
    assert!(parent.lock().unwrap().element.object().is(&data.object()));
    let old = snapshot(&first).unwrap().1;
    let copy = fork(&data).unwrap();
    update(&data, |v| *v = Coef::Int(7.into())).unwrap();
    assert_eq!(*snapshot(&second).unwrap().1, Coef::Int(7.into()));
    assert_eq!(*old, Coef::Int(3.into()));
    assert_eq!(**copy.lock().unwrap().scalar(), Coef::Int(3.into()));
    drop(parent);
    drop(data);
    drop(first);
    assert!(weak_parent.is_alive());
    drop(second);
    assert!(!weak_parent.is_alive());
    assert!(!weak_storage.is_alive());
}

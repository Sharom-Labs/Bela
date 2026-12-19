use super::*;
#[test]
fn native_records_compare_by_slots_not_allocation() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let a = construct(&c).unwrap();
    let b = construct(&c).unwrap();
    let same = attr::call(&c, &a, "__eq__", vec![b.clone()]).unwrap();
    assert!(c.truthy(&same).unwrap());
    let ne = attr::call(&c, &a, "__ne__", vec![b.clone()]).unwrap();
    assert!(!c.truthy(&ne).unwrap());
    attr::set(&c, &b, "v", Value::int(1)).unwrap();
    let different = attr::call(&c, &a, "__eq__", vec![b]).unwrap();
    assert!(!c.truthy(&different).unwrap());
}

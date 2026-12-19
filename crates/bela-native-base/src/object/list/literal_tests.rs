use super::*;

#[test]
fn fresh_list_primitive_preserves_mutable_aliases_without_a_runtime() {
    let c = crate::protocols::native_ctx();
    let first = c.host.fresh_list(vec![]).unwrap();
    let alias = first.clone();
    let second = c.host.fresh_list(vec![]).unwrap();
    let first = of(&first).unwrap();
    let alias = of(&alias).unwrap();
    let second = of(&second).unwrap();
    assert!(first.object().is(&alias.object()));
    assert!(!first.object().is(&second.object()));
    append(&first, Value::int(1)).unwrap();
    assert_eq!(len(&alias).unwrap(), 1);
    assert_eq!(len(&second).unwrap(), 0);
}

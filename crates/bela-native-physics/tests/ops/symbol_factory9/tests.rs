use super::*;
use crate::class_identity::Identity;
#[test]
fn native_counter_is_live_and_symbols_are_ordered() {
    let c = crate::protocols::native_ctx();
    let value = Identity::construct(&CLASS.identity(), &c, &[Value::str("s")], &[]).unwrap();
    for expected in ["s0", "s1"] {
        let symbol = attr::call(&c, &value, "_next", vec![]).unwrap();
        assert_eq!(c.host.to_str(&symbol).unwrap(), expected);
    }
    attr::call(&c, &value, "_set_counter", vec![Value::int(9)]).unwrap();
    assert_eq!(
        c.host
            .to_str(&attr::call(&c, &value, "_next", vec![]).unwrap())
            .unwrap(),
        "s9"
    );
    assert_eq!(
        c.host
            .to_str(&attr::get(&c, &value, "_counter").unwrap())
            .unwrap(),
        "10"
    );
}

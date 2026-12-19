use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_ordinal() {
    let op = find("sympy.utilities.misc.ordinal").unwrap();
    assert!(std::ptr::eq(op, find("ordinal").unwrap()));
    let ctx = Ctx::new(Context::global(), &NativeHost);
    let call = |value| op.run(&ctx, &bind::<&str>(op, vec![value], []).unwrap());
    for (number, expected) in [(2, "2nd"), (12, "12th"), (103, "103rd")] {
        let value = call(Value::int(number)).unwrap();
        assert!(matches!(value, Value::Str(ref text) if text.as_ref() == expected));
    }
    let error = call(Value::Float(1.5)).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("ValueError"));
}

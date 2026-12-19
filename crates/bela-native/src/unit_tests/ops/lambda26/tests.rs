use super::*;
use crate::{NativeHost, bind};

#[test]
fn native_lambda_printer_and_validation() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let x = Value::Expr(c.core.symbol("x"));
    let a = bind(&LAMBDAREPR, vec![x.clone()], Vec::<(String, Value)>::new()).unwrap();
    assert!(matches!(LAMBDAREPR.run(&c, &a).unwrap(), Value::Str(s) if &*s == "x"));
    let a = bind(&LAMBDAREPR, vec![x], vec![("foo", Value::int(1))]).unwrap();
    let err = LAMBDAREPR.run(&c, &a).unwrap_err();
    assert_eq!(crate::exception_class(&err), Some("TypeError"));
    assert_eq!(crate::error_message(&err), "Unknown setting 'foo'.");
}

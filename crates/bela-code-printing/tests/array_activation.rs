//! Standalone printer callers only gain tensor rules after tensor is installed.

use bela_code_printing::code::{Class, CodePrinter};
use bela_core::Context;
use bela_tensor::array_expr::{ArrClass, raw};

#[test]
fn code_printing_does_not_install_tensor_implicitly() {
    let cx = Context::new();
    let mut printer = CodePrinter::with_defaults(Class::Array);
    assert!(!bela_tensor::is_installed());
    assert_eq!(printer.print(&cx.symbol("x")).unwrap(), "x");
    assert!(!bela_tensor::is_installed());

    let array = raw(&cx, ArrClass::OneArray, vec![cx.int(2), cx.int(3)]);
    assert!(bela_tensor::is_installed());
    assert_eq!(printer.print(&array).unwrap(), "numpy.ones((2,3,))");
}

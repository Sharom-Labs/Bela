//! Kernel-owned tests linked by the facade so the complete table is present.
use super::{call, text};
use crate::Value;

#[test]
fn core_state_and_conversion() {
    let s = |x: &str| Value::str(x);
    assert_eq!(text(call("sympify", vec![s("2*x + 3*x")], vec![])), "5*x");
    assert_eq!(text(call("sympify", vec![s("(1, x)")], vec![])), "(1, x)");
    assert_eq!(
        text(call(
            "sympify",
            vec![s("x")],
            vec![("strict", Value::Bool(true))]
        )),
        "SympifyError: SympifyError: 'x'"
    );
    assert_eq!(text(call("clear_cache", vec![], vec![])), "None");
    assert!(bela_core::parameters::get("evaluate").unwrap());
}

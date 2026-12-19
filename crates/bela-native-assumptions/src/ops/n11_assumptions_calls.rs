// native-module: private
//! Existing operation pointers, selected once outside owner loops.
use crate::Op;
use std::sync::OnceLock;

pub(super) fn sympify() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("sympify").expect("registered sympify"))
}

pub(super) fn invoke() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("_native_invoke").expect("registered _native_invoke"))
}

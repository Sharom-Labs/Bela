// native-module: private
//! Existing operation pointers, selected once outside owner loops.
use crate::Op;
use std::sync::OnceLock;

pub(super) fn simplify() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("simplify").expect("registered simplify"))
}

pub(super) fn subs() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Basic.subs").expect("registered Basic.subs"))
}

pub(super) fn atoms() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Basic.atoms").expect("registered Basic.atoms"))
}

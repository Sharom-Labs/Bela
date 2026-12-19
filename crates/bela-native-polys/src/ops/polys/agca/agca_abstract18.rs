//! Shared-table operations of `sympy.polys.agca.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::NativeError;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `identity_hom(self)`
pub static MODULE_IDENTITY_HOM: Op = Op::method(
    "Module.identity_hom",
    "sympy.polys.agca.modules.Module.identity_hom",
    "Module",
    &[pos("self", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

/// `is_submodule(self, other)`
pub static MODULE_IS_SUBMODULE: Op = Op::method(
    "Module.is_submodule",
    "sympy.polys.agca.modules.Module.is_submodule",
    "Module",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

/// `is_zero(self)`
pub static MODULE_IS_ZERO: Op = Op::method(
    "Module.is_zero",
    "sympy.polys.agca.modules.Module.is_zero",
    "Module",
    &[pos("self", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

/// `multiply_ideal(self, other)`
pub static MODULE_MULTIPLY_IDEAL: Op = Op::method(
    "Module.multiply_ideal",
    "sympy.polys.agca.modules.Module.multiply_ideal",
    "Module",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

/// `quotient_module(self, other)`
pub static MODULE_QUOTIENT_MODULE: Op = Op::method(
    "Module.quotient_module",
    "sympy.polys.agca.modules.Module.quotient_module",
    "Module",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

/// `submodule(self, *gens)`
pub static MODULE_SUBMODULE: Op = Op::method(
    "Module.submodule",
    "sympy.polys.agca.modules.Module.submodule",
    "Module",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    abstract_method,
)
.borrow_objects();

crate::register_ops! {
    MODULE_IDENTITY_HOM,
    MODULE_IS_SUBMODULE,
    MODULE_IS_ZERO,
    MODULE_MULTIPLY_IDEAL,
    MODULE_QUOTIENT_MODULE,
    MODULE_SUBMODULE,
}

// These six source bodies do nothing except `raise NotImplementedError`.
// Preserve an empty argument tuple, not NotImplementedError("").
pub fn abstract_method(c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(NativeError::raised(
        c,
        "builtins",
        "NotImplementedError",
        vec![],
    ))
}

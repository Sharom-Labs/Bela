//! Shared-table operations of `sympy.physics.quantum.gate` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use bela_physics::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use std::sync::OnceLock;

pub const MODULE: &str = "sympy.physics.quantum.gate";

/// The standalone module's canonical cache owner. Python keeps its existing
/// module instance instead; neither runtime bypasses the cache's live methods.
pub fn native_cache() -> Result<Value> {
    static CACHE: OnceLock<Value> = OnceLock::new();
    if let Some(cache) = CACHE.get() {
        return Ok(cache.clone());
    }
    let c = crate::protocols::native_ctx();
    let cache = crate::class_identity::Identity::construct(
        &crate::object::class::all().find(|spec| spec.key == "sympy.physics.quantum.matrixcache.MatrixCache").expect("registered MatrixCache").identity(),
        &c,
        &[],
        &[],
    )?;
    for name in [
        "eye2", "op11", "op00", "op10", "op01", "X", "Y", "Z", "S", "T", "H", "Hsqrt2", "SWAP",
        "ZX", "ZY",
    ] {
        let matrix = Value::Shared(
            crate::shared::Shared::new(
                "MutableDenseMatrix",
                bela_core::matrix_data::MatrixStorage::new(c.core.cached_matrix(name)?, true),
            )
            .object(),
        );
        attr::call(&c, &cache, "cache_matrix", vec![Value::str(name), matrix])?;
    }
    // Publish only fully initialized owners. No lock is held across protocols.
    Ok(CACHE.get_or_init(|| cache).clone())
}

/// The source's live module lookup and get_matrix call, in that order. Its
/// unused receiver is deliberately not coerced or inspected.
pub fn cached(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let default = if c.host.exports_containers() {
        Value::None
    } else {
        native_cache()?
    };
    let cache = c
        .host
        .module_namespace_value(MODULE, "matrix_cache", default)?;
    attr::call(c, &cache, "get_matrix", vec![Value::str(name), a.value(1)])
}

/// `get_target_matrix(self, format='sympy')`
pub static IDENTITYGATE_GET_TARGET_MATRIX: Op = Op::method(
    "IdentityGate.get_target_matrix",
    "sympy.physics.quantum.gate.IdentityGate.get_target_matrix",
    "IdentityGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    identitygate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "IdentityGate");

pub fn identitygate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "eye2")
}

crate::register_ops! {
    IDENTITYGATE_GET_TARGET_MATRIX,
    XGATE_GET_TARGET_MATRIX,
    YGATE_GET_TARGET_MATRIX,
    ZGATE_GET_TARGET_MATRIX,
    PHASEGATE_GET_TARGET_MATRIX,
    TGATE_GET_TARGET_MATRIX,
    SWAPGATE_GET_TARGET_MATRIX,
}

/// `get_target_matrix(self, format='sympy')`
pub static XGATE_GET_TARGET_MATRIX: Op = Op::method(
    "XGate.get_target_matrix",
    "sympy.physics.quantum.gate.XGate.get_target_matrix",
    "XGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    xgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "XGate");

pub fn xgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "X")
}

/// `get_target_matrix(self, format='sympy')`
pub static YGATE_GET_TARGET_MATRIX: Op = Op::method(
    "YGate.get_target_matrix",
    "sympy.physics.quantum.gate.YGate.get_target_matrix",
    "YGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    ygate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "YGate");

pub fn ygate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "Y")
}

/// `get_target_matrix(self, format='sympy')`
pub static ZGATE_GET_TARGET_MATRIX: Op = Op::method(
    "ZGate.get_target_matrix",
    "sympy.physics.quantum.gate.ZGate.get_target_matrix",
    "ZGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    zgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "ZGate");

pub fn zgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "Z")
}

/// `get_target_matrix(self, format='sympy')`
pub static PHASEGATE_GET_TARGET_MATRIX: Op = Op::method(
    "PhaseGate.get_target_matrix",
    "sympy.physics.quantum.gate.PhaseGate.get_target_matrix",
    "PhaseGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    phasegate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "PhaseGate");

pub fn phasegate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "S")
}

/// `get_target_matrix(self, format='sympy')`
pub static TGATE_GET_TARGET_MATRIX: Op = Op::method(
    "TGate.get_target_matrix",
    "sympy.physics.quantum.gate.TGate.get_target_matrix",
    "TGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    tgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "TGate");

pub fn tgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "T")
}

/// `get_target_matrix(self, format='sympy')`
pub static SWAPGATE_GET_TARGET_MATRIX: Op = Op::method(
    "SwapGate.get_target_matrix",
    "sympy.physics.quantum.gate.SwapGate.get_target_matrix",
    "SwapGate",
    &[
        pos("self", Ty::Any),
        opt("format", Ty::Any, Lit::Str("sympy")),
    ],
    Ty::Any,
    swapgate_get_target_matrix,
)
.borrow_objects()
.runtime_class(MODULE, "SwapGate");

pub fn swapgate_get_target_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, a, "SWAP")
}

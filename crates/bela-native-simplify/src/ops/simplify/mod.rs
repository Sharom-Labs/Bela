//! `sympy.simplify`: `simplify`, `powsimp`, `radsimp`, `collect`,
//! `nsimplify`, the one-expression simplifications (`ratsimp`,
//! `gammasimp`, `sqrtdenest`, ...) and the `Expr`/`Basic` methods that
//! call them.

use bela_core::{Error, Expr, Number};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

pub mod basic;
pub mod fu;
pub mod heuristics;
pub mod methods;
pub mod posify;
pub mod radsimp;
pub mod ratsimp;
pub mod trigsimp;

pub use basic::{
    BESSELSIMP, CLEAR_COEFFICIENTS, COMBSIMP, EXPTRIGSIMP, GAMMASIMP, HYPEREXPAND, HYPERSIMILAR,
    HYPERSIMP, INVERSECOMBINE, IS_ALGEBRAIC, IS_SQRT, KRONECKERSIMP, LOGCOMBINE, NC_SIMPLIFY,
    NTHROOT, POWDENEST, RATSIMP, SEPARATEVARS, SIGNSIMP, SQRTDENEST,
};
pub use fu::{
    AS_F_SIGN_1, FU, L, SINCOS_TO_SUM, TR0, TR1, TR2, TR2I, TR3, TR4, TR5, TR6, TR7, TR8, TR9,
    TR10, TR10I, TR11, TR12, TR12I, TR13, TR14, TR15, TR16, TR22, TR111, TRIG_SPLIT, TRMORRIE,
    TRPOWER,
};
pub use heuristics::with_units;
pub use heuristics::{NSIMPLIFY, POWSIMP, SIMPLIFY};
pub use methods::{
    EXPR_COLLECT, EXPR_COMBSIMP, EXPR_GAMMASIMP, EXPR_NSIMPLIFY, EXPR_POWSIMP, EXPR_RADSIMP,
    EXPR_RATSIMP,
};
pub use posify::{NFLOAT, POSIFY};
pub use radsimp::{
    COLLECT, COLLECT_ABS, COLLECT_CONST, COLLECT_SQRT, DENOM, FRACTION, NUMER, RAD_RATIONALIZE,
    RADSIMP, RCOLLECT, SPLIT_SURDS,
};
pub use ratsimp::RATSIMPMODPRIME;
pub use trigsimp::{EXPR_TRIGSIMP, FUTRIG, TRIGSIMP, TRIGSIMP_GROEBNER, TRIGSIMP_OLD};

/// A SymPy object (`isinstance(v, Basic)`).
fn is_basic(v: &Value) -> bool {
    match &(v) {
        Value::Expr(_) => true,
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }
}

/// Python's `operator.index(v)` as a machine integer.
fn py_index(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    let overflow = || {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C ssize_t".into(),
        ))
    };
    match v {
        Value::Int(i) => i.to_i64().ok_or_else(overflow),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => i.to_i64().ok_or_else(overflow),
            _ => Err(not_an_index(ctx, v)),
        },
        _ => Err(not_an_index(ctx, v)),
    }
}

fn not_an_index(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "'{}' object cannot be interpreted as an integer",
        ctx.host.type_name(v)
    )))
}

/// An `evaluate=None` flag: None reads the thread's `evaluate`.
fn evaluate_flag(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    match v {
        Value::None => Ok(bela_core::parameters::evaluate()),
        v => ctx.truthy(v),
    }
}

fn expr(e: Expr) -> Value {
    Value::Expr(e)
}

//! Borrowed kernel helpers supplied by the kernel operation owner.
//!
//! Runtime metadata carries these function pointers, not a dependency on the
//! operation crate. Arguments, context and retained values pass through as-is.
use bela_core::Expr;

use crate::{Ctx, Result, Value};

pub const HELPERS_KEY: &str = "sympy_bela.kernel.helpers/v1";
pub type Replacement = (Value, Vec<(Value, Value)>);
pub type SubstitutionPairs = Option<(Vec<(Expr, Expr)>, bool)>;
pub type Replace = fn(&Ctx<'_>, &Expr, &Value, &Value, bool, &Value) -> Result<Replacement>;
pub type SubsPairs = fn(&Ctx<'_>, &[Value], &[(&str, Value)]) -> Result<SubstitutionPairs>;

pub struct Helpers {
    /// Original descriptor addresses for staged base callers. This is not a
    /// registration group and cannot change table order or duplicate priority.
    pub operation_refs: &'static [&'static crate::Op],
    pub replace: Replace,
    pub subs_pairs: SubsPairs,
    pub foreign_receiver: crate::op::ForeignReceiver,
}

// Borrowed owner callback: evalf retains the exact old round_expr entry.
pub type RoundExpr = fn(&Ctx<'_>, &Expr, &Value) -> Result<Value>;
pub fn round_expr(c: &Ctx<'_>, e: &Expr, n: &Value) -> Result<Value> {
    static ROUND: std::sync::OnceLock<&'static RoundExpr> = std::sync::OnceLock::new();
    ROUND.get_or_init(|| {
        crate::registry::service("sympy_bela.round_expr/v1").expect("rounding owner service")
    })(c, e, n)
}

// Borrowed combinatorics readers for tensor consumers, no reverse area edge.
pub struct Combinatorics {
    pub try_af: fn(&Ctx<'_>, &Value) -> Result<Option<Vec<usize>>>,
    pub is_object: fn(&Value) -> bool,
}
pub fn combinatorics() -> &'static Combinatorics {
    static HELPERS: std::sync::OnceLock<&'static Combinatorics> = std::sync::OnceLock::new();
    HELPERS.get_or_init(|| {
        crate::registry::service("sympy_bela.combinatorics.readers/v1")
            .expect("combinatorics readers")
    })
}

/// Dispatch the composed core owner's unbound-receiver protocol.
pub fn foreign_receiver(
    op: &crate::Op,
    ctx: &Ctx<'_>,
    args: &crate::Args,
) -> Option<Result<Value>> {
    static HELPERS: std::sync::OnceLock<&'static Helpers> = std::sync::OnceLock::new();
    let helpers =
        HELPERS.get_or_init(|| crate::registry::service(HELPERS_KEY).expect("core kernel helpers"));
    (helpers.foreign_receiver)(op, ctx, args)
}

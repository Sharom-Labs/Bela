//! Shared-table operations of `sympy.physics.wigner` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use bela_physics::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `wigner_9j(j_1, j_2, j_3, j_4, j_5, j_6, j_7, j_8, j_9, prec=None)`
pub static WIGNER_9J: Op = Op::function(
    "wigner_9j",
    "sympy.physics.wigner.wigner_9j",
    &[
        pos("j_1", Ty::Any),
        pos("j_2", Ty::Any),
        pos("j_3", Ty::Any),
        pos("j_4", Ty::Any),
        pos("j_5", Ty::Any),
        pos("j_6", Ty::Any),
        pos("j_7", Ty::Any),
        pos("j_8", Ty::Any),
        pos("j_9", Ty::Any),
        opt("prec", Ty::Int, Lit::None),
    ],
    Ty::Any,
    wigner_9j,
);

fn wigner_9j(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = (0..9)
        .map(|i| a.expr(c, i))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .expect("nine arguments");
    let prec = if a.value(9).is_none() {
        None
    } else {
        Some(a.int(c, 9)?)
    };
    Ok(Value::Expr(c.core.wigner_9j(&args, prec)?))
}

crate::register_ops! {
    WIGNER_9J,
}

//! `RootSum.doit` (`sympy.polys.rootoftools`).

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varkw};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static ROOTSUM_DOIT: Op = Op::method(
    "RootSum.doit",
    "sympy.polys.rootoftools.RootSum.doit",
    "RootSum",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Expr,
    rootsum_doit,
);

/// `R.doit(**hints)`: the sum over the roots (the sum itself when
/// `roots=False` or when the roots are not all found).
fn rootsum_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if let Some((_, v)) = a.varkw.iter().find(|(k, _)| k == "roots")
        && !ctx.truthy(v)?
    {
        return Ok(Value::Expr(e));
    }
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| core.doit(&e))?))
}

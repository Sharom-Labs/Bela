//! Boolean policy is shared; actual is_zero replacements remain runtime data.
use super::super::dense::basic;
use crate::dense_polynomial::DensePolynomialValue;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// Common default for the explicit slot and the native runtime's generic truth.
pub fn default_value(ctx: &Ctx<'_>, f: &DensePolynomialValue) -> Result<bool> {
    let level =
        i64::try_from(f.lev).map_err(|_| Error::Overflow("polynomial level too large".into()))?;
    Ok(!basic::zero_p(ctx, &f.representation(), level)?)
}

pub static BOOL: Op = Op::method(
    "DMP.__bool__",
    "sympy.polys.polyclasses.DMP.__bool__",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        if ctx.host.overrides(&f, "is_zero") {
            let is_zero = ctx.host.get_attr(&f, "is_zero")?;
            return Ok(Value::Bool(!ctx.truthy(&is_zero)?));
        }
        let snapshot = ctx
            .host
            .dense_polynomial_snapshot(&f)?
            .ok_or_else(|| Error::Type("dense polynomial expected".into()))?;
        Ok(Value::Bool(default_value(ctx, &snapshot)?))
    },
)
.borrow_objects();

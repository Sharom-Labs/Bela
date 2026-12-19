//! Native `kronecker_delta(i, j)` and `levi_civita(*indices)`.
use bela_core::Func;

use crate::op::{Ty, pos, varargs};
use crate::{Op, Value};

pub static KRONECKER_DELTA: Op = Op::function(
    "native.kronecker_delta",
    "sympy_bela.ext.native.kronecker_delta",
    &[pos("i", Ty::Basic), pos("j", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let (i, j) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(Value::Expr(c.core.func(Func::KroneckerDelta, &[i, j])?))
    },
)
.native_construction()
.source_documentation(Some("The Kronecker delta: 1 if i == j, otherwise 0."));

pub static LEVI_CIVITA: Op = Op::function(
    "native.levi_civita",
    "sympy_bela.ext.native.levi_civita",
    &[varargs("indices", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let indices = a.varargs_exprs(c)?;
        Ok(Value::Expr(c.core.func(Func::LeviCivita, &indices)?))
    },
)
.native_construction()
.source_documentation(Some(
    "The Levi-Civita symbol: the sign of the permutation of its integer indices, \
     0 if two are equal.",
));

crate::register_ops! { KRONECKER_DELTA, LEVI_CIVITA }

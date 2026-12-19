//! Native `polylog(z, order=s)` and `lerch_transcendent(z, s=, a=)`: the
//! main variable first, the other parameters keyword-only (native API
//! design, "Functions sweep"). SymPy's `polylog(s, z)` puts the order first.
use bela_core::Func;

use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

pub static POLYLOG: Op = Op::function(
    "native.polylog",
    "sympy_bela.ext.native.polylog",
    &[pos("z", Ty::Basic), kwonly_required("order", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let (z, order) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(Value::Expr(c.core.func(Func::Polylog, &[order, z])?))
    },
)
.native_construction()
.missing_argument_hint("pass the order by keyword: polylog(z, order=s)")
.positional_overflow_hint(
    "polylog(z, order=s); SymPy's order (s, z) is the reverse, so the order is keyword-only",
)
.source_documentation(Some(
    "The polylogarithm Li_s(z), the sum over k >= 1 of z**k/k**s for |z| < 1 and its \
     analytic continuation; order= is s.",
));

pub static LERCH_TRANSCENDENT: Op = Op::function(
    "native.lerch_transcendent",
    "sympy_bela.ext.native.lerch_transcendent",
    &[
        pos("z", Ty::Basic),
        kwonly_required("s", Ty::Basic),
        kwonly_required("a", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        let (z, s, shift) = (a.expr(c, 0)?, a.expr(c, 1)?, a.expr(c, 2)?);
        Ok(Value::Expr(c.core.func(Func::Lerchphi, &[z, s, shift])?))
    },
)
.native_construction()
.missing_argument_hint("pass both parameters by keyword: lerch_transcendent(z, s=s, a=a)")
.positional_overflow_hint("lerch_transcendent(z, s=s, a=a); s and a are keyword-only")
.source_documentation(Some(
    "The Lerch transcendent Phi(z, s, a), the sum over n >= 0 of z**n/(n + a)**s and its \
     analytic continuation.",
));

crate::register_ops! { POLYLOG, LERCH_TRANSCENDENT }

//! Native exponential and logarithms: `exp(x)`, `ln(x)` and
//! `log(x, base=b)`. `log` has no default base, because it means base e, 10
//! or 2 depending on the reader (native API design, "Functions sweep").
//! `lambert_w(x, branch=0)`, the inverse of w*exp(w), is here too.
use bela_core::Func;

use crate::op::{Lit, Ty, kwonly, kwonly_required, pos};
use crate::{Op, Value};

pub static EXP: Op = Op::function(
    "native.exp",
    "sympy_bela.ext.native.exp",
    &[pos("x", Ty::Basic)],
    Ty::Basic,
    |c, a| Ok(Value::Expr(c.core.func(Func::Exp, &[a.expr(c, 0)?])?)),
)
.native_construction()
.source_documentation(Some("The exponential function, e**x."));

pub static LN: Op = Op::function(
    "native.ln",
    "sympy_bela.ext.native.ln",
    &[pos("x", Ty::Basic)],
    Ty::Basic,
    |c, a| Ok(Value::Expr(c.core.func(Func::Log, &[a.expr(c, 0)?])?)),
)
.native_construction()
.source_documentation(Some(
    "The natural logarithm (principal branch). For other bases use log(x, base=b).",
));

pub static LOG: Op = Op::function(
    "native.log",
    "sympy_bela.ext.native.log",
    &[pos("x", Ty::Basic), kwonly_required("base", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let (x, base) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(Value::Expr(c.core.func(Func::Log, &[x, base])?))
    },
)
.native_construction()
.missing_argument_hint("use ln(x) for the natural logarithm or log(x, base=b) for base b")
.positional_overflow_hint("log(x, base=b)")
.source_documentation(Some(
    "The logarithm of x to the given base. The base is required: use ln(x) for the \
     natural logarithm.",
));

pub static LAMBERT_W: Op = Op::function(
    "native.lambert_w",
    "sympy_bela.ext.native.lambert_w",
    &[
        pos("x", Ty::Basic),
        kwonly("branch", Ty::Basic, Lit::Int(0)),
    ],
    Ty::Basic,
    |c, a| {
        let (x, branch) = (a.expr(c, 0)?, a.expr(c, 1)?);
        // SymPy writes the principal branch with one argument.
        let args = if branch.is_zero() {
            vec![x]
        } else {
            vec![x, branch]
        };
        Ok(Value::Expr(c.core.func(Func::LambertW, &args)?))
    },
)
.native_construction()
.positional_overflow_hint("lambert_w(x, branch=k); the branch is keyword-only")
.source_documentation(Some(
    "The Lambert W function, the solution w of w*exp(w) == x on branch k: branch=0 (the \
     default) is the principal branch, real for x >= -1/e; branch=-1 is the other real \
     branch on [-1/e, 0).",
));

crate::register_ops! { EXP, LN, LOG, LAMBERT_W }

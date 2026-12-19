//! Native `heaviside(x, at_zero=...)` and `dirac_delta(x)`. The value of
//! the step at 0 differs between SymPy, Mathematica and NumPy, so without
//! `at_zero=` the step is undefined there (native API design, "Functions
//! sweep"); `heaviside.with_options(at_zero=...)` chooses once.
use bela_core::{Error, Func};

use crate::op::{Lit, Ty, kwonly, pos};
use crate::{Op, Value};

pub static HEAVISIDE: Op = Op::function(
    "native.heaviside",
    "sympy_bela.ext.native.heaviside",
    &[pos("x", Ty::Basic), kwonly("at_zero", Ty::Any, Lit::None)],
    Ty::Basic,
    |c, a| {
        let x = a.expr(c, 0)?;
        let at_zero = match a.opt_expr(c, 1)? {
            Some(value) => value,
            None if x.is_zero() => {
                return Err(Error::InvalidArgument(
                    "heaviside(0) is undefined without at_zero=; pass the value at 0 \
                     (for example at_zero=0, 1/2 or 1)"
                        .into(),
                )
                .into());
            }
            // SymPy's representation of a step left undefined at 0.
            None => c.core.nan(),
        };
        Ok(Value::Expr(c.core.func(Func::Heaviside, &[x, at_zero])?))
    },
)
.native_construction()
.source_documentation(Some(
    "The unit step: 0 for x < 0, 1 for x > 0, and at_zero at x = 0. Without at_zero \
     the step is undefined at 0.",
));

pub static DIRAC_DELTA: Op = Op::function(
    "native.dirac_delta",
    "sympy_bela.ext.native.dirac_delta",
    &[pos("x", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            c.core.func(Func::DiracDelta, &[a.expr(c, 0)?])?,
        ))
    },
)
.native_construction()
.source_documentation(Some(
    "The Dirac delta distribution, the derivative of the unit step heaviside(x).",
));

crate::register_ops! { HEAVISIDE, DIRAC_DELTA }

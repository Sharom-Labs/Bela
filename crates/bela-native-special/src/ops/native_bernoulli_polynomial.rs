//! B_n(x) has one convention, unlike the Bernoulli number B_1.
use bela_core::Func;

use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

pub static BERNOULLI_POLYNOMIAL: Op = Op::function(
    "native.bernoulli_polynomial",
    "sympy_bela.special.bernoulli_polynomial",
    &[pos("x", Ty::Basic), kwonly_required("degree", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let (x, n) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(Value::Expr(c.core.func(Func::Bernoulli, &[n, x])?))
    },
)
.native_construction()
.source_documentation(Some(
    "The Bernoulli polynomial of the specified degree, evaluated at x. Symbolic arguments and large exact computations are kept unevaluated.",
));

crate::register_ops! { BERNOULLI_POLYNOMIAL }

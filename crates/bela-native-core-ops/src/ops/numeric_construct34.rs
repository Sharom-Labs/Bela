//! Exact rational construction using the existing unreduced engine number.

use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Integer, Number};

/// `from_coprime_ints(cls, p: int, q: int) -> Rational`.
pub static RATIONAL_FROM_COPRIME_INTS: Op = Op::method(
    "Rational.from_coprime_ints",
    "sympy.core.numbers.Rational.from_coprime_ints",
    "Rational",
    &[pos("cls", Ty::Any), pos("p", Ty::Any), pos("q", Ty::Any)],
    Ty::Any,
    rational_from_coprime_ints,
)
.classmethod()
.annotations(&[("p", "int"), ("q", "int"), ("return", "Rational")])
.borrow_objects();

fn rational_from_coprime_ints(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The machine-integer binder truncates the accepted range. This
    // protocol retains the exact arbitrary-precision native integer owner.
    let p = c.host.index_integer(&a.value(1))?;
    let q = c.host.index_integer(&a.value(2))?;
    // The source explicitly requires q > 0 and promises no behavior outside
    // that precondition. Never put a zero/negative denominator into the owner.
    if q <= Integer::from(0) {
        return Err(Error::InvalidArgument("q must be positive".into()).into());
    }
    let shortcut = q == Integer::from(1) || (p == Integer::from(1) && q == Integer::from(2));
    let expression = c.core.number(Number::rational_unreduced(p, q));
    if shortcut {
        return Ok(Value::Expr(expression));
    }
    c.host.allocate_expression_class(&a.value(0), &expression)
}

crate::register_ops! {
    RATIONAL_FROM_COPRIME_INTS,
}

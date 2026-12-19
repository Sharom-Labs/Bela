//! CB1 group-number and Schur-number helpers.
use crate::Value;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::ops::combinatorics::support as s;
use crate::raw_ops::{binary, operand, true_divide};
use num_traits::ToPrimitive;
use bela_combinatorics::{group_numbers as gn, schur};
use bela_core::Error;

pub static HOLDER: Op = Op::function(
    "_holder_formula", "sympy.combinatorics.group_numbers._holder_formula",
    &[pos("prime_factors", Ty::Any)], Ty::Any,
    |c, a| {
        let primes = super::slim_cb1_support::map_iter(c, &a.value(0), |p| super::slim_cb1_support::bigint(c, &p))?;
        Ok(s::big(gn::holder_formula(&primes)))
    },
);
pub static SCHUR_LOWER_BOUND: Op = Op::method(
    "SchurNumber.lower_bound", "sympy.combinatorics.schur_number.SchurNumber.lower_bound",
    "SchurNumber", &[pos("self", Ty::Any)], Ty::Any,
    |c, a| {
        let args = s::items(c, &attr::get(c, &a.value(0), "args")?)?;
        let f = super::slim_cb1_support::arg(&args, 0)?;
        if c.truthy(&attr::get(c, f, "is_Integer")?)? {
            let n = s::py_int(c, f)?;
            let k = n.to_u64().ok_or_else(|| Error::Overflow("can't convert negative int to unsigned".into()))?;
            return Ok(schur::lower_bound(k).map_or(Value::None, |n| s::integer(c, n)));
        }
        let three = Value::int(3);
        let power = if let Some(value) = operand(c, f, "__rpow__")? {
            Value::Expr(c.core.pow(&c.core.integer(3), &c.sympify_expr(&value)?)?)
        } else {
            c.host.binary_object("**", &three, f)?.ok_or_else(|| Error::Type("unsupported operand for power".into()))?
        };
        let numerator = binary(c, crate::Arith::Sub, &power, &Value::int(1))?;
        true_divide(c, &numerator, &Value::int(2))
    },
).borrow_objects();
crate::register_ops! { HOLDER, SCHUR_LOWER_BOUND, }

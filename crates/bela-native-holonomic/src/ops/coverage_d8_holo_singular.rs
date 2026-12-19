//! Singularity is membership in the leading coefficient's roots, not substitution.
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static DIFFERENTIALOPERATOR_IS_SINGULAR: Op = Op::method(
    "DifferentialOperator.is_singular",
    "sympy.holonomic.holonomic.DifferentialOperator.is_singular",
    "DifferentialOperator",
    &[pos("self", Ty::Any), pos("x0", Ty::Any)],
    Ty::Any,
    is_singular,
)
.borrow_objects();

crate::register_ops! { DIFFERENTIALOPERATOR_IS_SINGULAR, }

fn is_singular(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let parent = attr::get(c, &this, "parent")?;
    let domain = attr::get(c, &parent, "base")?;
    let roots = base::global_value(
        c,
        "sympy.holonomic.holonomic",
        "roots",
        Value::Builtin("roots"),
    )?;
    let convert = attr::get(c, &domain, "to_sympy")?;
    let coefficients = attr::get(c, &this, "listofpoly")?;
    let leading = slot::get_item(c, &coefficients, &Value::int(-1))?;
    let polynomial = base::construct(c, &convert, vec![leading], vec![])?;
    let variable = attr::get(c, &this, "x")?;
    let zeros = base::construct(c, &roots, vec![polynomial, variable], vec![])?;
    Ok(Value::Bool(slot::contains(c, &zeros, &a.value(1))?))
}

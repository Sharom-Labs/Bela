//! Boolean ANF and second-quantization dummy substitution over existing kernels.
use crate::object::{attr, copy};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_logic::prelude::*;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::secondquant::PrettyIndices;

pub static BOOLEANFUNCTION_TO_ANF: Op = Op::method(
    "BooleanFunction.to_anf",
    "sympy.logic.boolalg.BooleanFunction.to_anf",
    "BooleanFunction",
    &[
        pos("self", Ty::Expr),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    booleanfunction_to_anf,
);
fn booleanfunction_to_anf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.to_anf(&a.expr(c, 0)?, a.truthy(c, 1)?)?))
}

pub static SUBSTITUTE_DUMMIES: Op = Op::function(
    "substitute_dummies",
    "sympy.physics.secondquant.substitute_dummies",
    &[
        pos("expr", Ty::Any),
        opt("new_indices", Ty::Any, Lit::Bool(false)),
        opt("pretty_indices", Ty::Any, Lit::EmptyDict),
    ],
    Ty::Any,
    substitute_dummies,
)
.borrow_objects();
fn substitute_dummies(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pretty = copy::adopt_snapshot(c, a.value(2))?;
    let mut values = Vec::new();
    for key in ["above", "below", "general"] {
        values.push(attr::call(
            c,
            &pretty,
            "get",
            vec![Value::str(key), Value::str("")],
        )?);
    }
    let new_indices = a.truthy(c, 1)?;
    let text = |v: &Value| -> Result<String> {
        c.string_value(v).ok_or_else(|| {
            Error::Type(format!(
                "'{}' object cannot be converted to 'PyString'",
                c.host.type_name(v)
            ))
            .into()
        })
    };
    let pretty = PrettyIndices {
        above: text(&values[0])?,
        below: text(&values[1])?,
        general: text(&values[2])?,
    };
    let expr = c.sympify_expr(&a.value(0))?;
    Ok(Value::Expr(c.core.sq_substitute_dummies(
        &expr,
        new_indices,
        &pretty,
    )?))
}
crate::register_ops! { BOOLEANFUNCTION_TO_ANF, SUBSTITUTE_DUMMIES, }

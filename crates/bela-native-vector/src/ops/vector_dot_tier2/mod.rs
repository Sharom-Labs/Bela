//! Vector dot products and their captured directional-derivative callable.
use crate::object::callable::{Function, function};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Compound, Error};
use bela_vector as vector;
use bela_vector::prelude::ProductsContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;

pub static VECTOR_DOT: Op = Op::method(
    "Vector.dot",
    "sympy.vector.vector.Vector.dot",
    "Vector",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    vector_dot,
)
.borrow_objects();

fn vector_dot(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw_other = a.value(1);
    let other = c.convert(&raw_other).ok();
    let del = other
        .as_ref()
        .is_some_and(|e| vector::class(e) == Some(Compound::Del));
    if !del && !other.as_ref().is_some_and(|e| vector::family(e).is_some()) {
        return Err(Error::Type(format!(
            "{} is not a vector, dyadic or del operator",
            c.host.to_str(&raw_other)?
        ))
        .into());
    }
    if del {
        return Ok(function(Function {
            op: &DIRECTIONAL_DERIVATIVE,
            captures: Value::Tuple(vec![a.value(0)]),
            capture_names: &["self"],
            defaults: vec![],
            name: "directional_derivative",
            qualname: "Vector.dot.<locals>.directional_derivative",
            module: "sympy.vector.vector",
        }));
    }
    Ok(Value::Expr(c.core.vec_dot(
        &c.convert(&a.value(0))?,
        &other.expect("checked family"),
    )?))
}

static DIRECTIONAL_DERIVATIVE: Op = Op::function(
    "_vector_directional_derivative",
    "sympy_bela._runtime._vector_directional_derivative",
    &[pos("_captures", Ty::Any), pos("field", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = crate::context::readers::list(c, &a.value(0))?;
        let direction = c.core.import(&c.convert(&captures[0])?)?;
        let field = c.core.import(&c.sympify_expr(&a.value(1))?)?;
        Ok(Value::Expr(
            c.core.directional_derivative(&field, &direction)?,
        ))
    },
);

crate::register_ops! { VECTOR_DOT, DIRECTIONAL_DERIVATIVE, }

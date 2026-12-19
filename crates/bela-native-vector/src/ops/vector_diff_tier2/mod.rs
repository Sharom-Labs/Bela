//! Vector differentiation validates variables before mapping scalar derivatives.
use crate::object::base;
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static BASISDEPENDENT_DIFF: Op = Op::method(
    "BasisDependent.diff",
    "sympy.vector.basisdependent.BasisDependent.diff",
    "BasisDependent",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    basisdependent_diff,
)
.borrow_objects();

fn basisdependent_diff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for variable in &a.varargs {
        let class = base::global_value(
            c,
            "sympy.vector.basisdependent",
            "BasisDependent",
            Value::Class("BasisDependent".into()),
        )?;
        // Engine-owned vectors/dyadics have a checked family even where the
        // value-only host has no Python BasisDependent class object.
        if matches!(variable, Value::Expr(e) if bela_vector::family(e).is_some())
            || c.host.instance_of(variable, &class)?
        {
            return Err(Error::Type("Invalid arg for differentiation".into()).into());
        }
    }
    super::vector_maps_tier2::map(c, a, "df", "diff", a.varargs.clone())
}

crate::register_ops! { BASISDEPENDENT_DIFF, }

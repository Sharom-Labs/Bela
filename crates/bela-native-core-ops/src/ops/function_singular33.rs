//! Function singularity metadata and the shared lazy fuzzy-or traversal.
//! Scaffolded with `just new-op --class`; no default frontend math callback.

use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Func, Special, raw::FunctionRef};

/// `is_singular(cls, a)`
pub static FUNCTION_IS_SINGULAR: Op = Op::method(
    "Function.is_singular",
    "sympy.core.function.Function.is_singular",
    "Function",
    &[pos("cls", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    function_is_singular,
)
.classmethod()
.borrow_objects();

/// Project intrinsic class metadata, or read a runtime class's live descriptor.
fn singularities(c: &Ctx<'_>, class: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::get(c, class, "_singularities");
    }
    if matches!(class, Value::Class(name) if name.as_ref() == "Function") {
        return Ok(Value::None);
    }
    let Some(function) = c.host.function_reference(class)? else {
        return attr::get(c, class, "_singularities");
    };
    let FunctionRef::Builtin(function) = function else {
        // Native heads are actual Function classes, with the base's unknown
        // singularities. Runtime heads take the live descriptor path above.
        return Ok(Value::None);
    };
    let zoo = || c.core.special(Special::ComplexInfinity);
    let points = match function {
        Func::Re | Func::Im | Func::Sign | Func::Abs | Func::Arg | Func::Conjugate => {
            return Ok(Value::Bool(true));
        }
        Func::Exp
        | Func::Sin
        | Func::Cos
        | Func::Tan
        | Func::Cot
        | Func::Sec
        | Func::Csc
        | Func::Sinc
        | Func::Gamma => vec![zoo()],
        Func::Log => vec![c.core.zero(), zoo()],
        Func::LambertW => {
            let power = c
                .core
                .pow_unevaluated(&c.core.special(Special::E), &c.core.integer(-1))?;
            vec![c.core.neg(&power)?, zoo()]
        }
        Func::Asin | Func::Acos | Func::Asec | Func::Acsc | Func::Atan2 => {
            vec![c.core.one(), c.core.integer(-1), c.core.zero(), zoo()]
        }
        Func::Atan | Func::Acot => {
            let i = c.core.special(Special::ImaginaryUnit);
            vec![i.clone(), c.core.neg(&i)?]
        }
        _ if bela_printing::mro::mro_of_func(function).contains(&"Function") => {
            return Ok(Value::None);
        }
        _ => {
            return Err(Error::Attribute(format!(
                "type object '{}' has no attribute '_singularities'",
                function.name()
            ))
            .into());
        }
    };
    Ok(Value::Tuple(points.into_iter().map(Value::Expr).collect()))
}

fn function_is_singular(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let singularities = singularities(c, &a.value(0))?;
    let early = Value::Tuple(vec![Value::Bool(true), Value::None, Value::Bool(false)]);
    if slot::contains(c, &early, &singularities)? {
        return Ok(singularities);
    }
    let argument = a.value(1);
    // Runtime singleton identity uses its canonical singleton token, not a
    // freshly exported arbitrary Basic expression. Native nodes are interned.
    let zoo = if c.host.exports_containers() {
        Value::Builtin("zoo")
    } else {
        Value::Expr(c.core.special(Special::ComplexInfinity))
    };
    let iterator = c.host.iterator(&singularities)?;
    let mut unknown = false;
    while let Some(point) = c.host.next_object(&iterator)? {
        let value = if c.host.same_object(&point, &zoo) {
            attr::get(c, &argument, "is_infinite")?
        } else {
            let difference = crate::raw_ops::binary(c, crate::Arith::Sub, &argument, &point)?;
            attr::get(c, &difference, "is_zero")?
        };
        let fuzzy = c
            .host
            .call_operation(c, &super::speed_deferred4::S9, vec![value])?;
        if c.host.same_object(&fuzzy, &Value::Bool(true)) {
            return Ok(Value::Bool(true));
        }
        unknown |= c.host.same_object(&fuzzy, &Value::None);
    }
    Ok(if unknown {
        Value::None
    } else {
        Value::Bool(false)
    })
}

crate::register_ops! {
    FUNCTION_IS_SINGULAR,
}

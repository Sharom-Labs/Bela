//! Expression-valued code-printer helpers, shared by both adapters.
use crate::object::{attr, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::{Result, Value};
use num_traits::{Signed, ToPrimitive};

pub static FORTRAN_PRECEDENCE: Op = Op::function(
    "_fortran_precedence_form", "sympy_bela._runtime._fortran_precedence_form",
    &[pos("printer", Ty::Any), pos("expression", Ty::Any)], Ty::Expr,
    |c, a| {
        let settings = attr::get(c, &a.value(0), "_settings")?;
        let precision = slot::get_item(c, &settings, &Value::str("precision"))?;
        let precision = c.host.index_integer(&precision)?.to_i64().ok_or_else(||
            bela_core::Error::Overflow("Python int too large to convert to C long".into()))?;
        let expression = c.host.convert(c.core, &a.value(1))?;
        Ok(Value::Expr(bela_code_printing::code::fortran::precedence_form(&expression, precision)?))
    },
).borrow_objects();

fn index(value: num_bigint::BigInt) -> Result<usize> {
    if value.is_negative() {
        return Err(bela_core::Error::Overflow("can't convert negative int to unsigned".into()).into());
    }
    value.to_usize().ok_or_else(|| bela_core::Error::Overflow("int too big to convert".into()).into())
}

pub static RUST_CONDITION: Op = Op::function(
    "_rust_condition", "sympy_bela._runtime._rust_condition",
    &[pos("name", Ty::Str), pos("index", Ty::Any), varargs("args", Ty::Any)], Ty::Truthy,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        let index = index(c.host.index_integer(&a.value(1))?.to_big())?;
        let args = a.varargs.iter().map(|value| c.host.convert(c.core, value)).collect::<Result<Vec<_>>>()?;
        Ok(Value::Bool(bela_code_printing::code::rust::builtin_condition(&name, index, &args)))
    },
).borrow_objects();

pub fn rust_prepare(c: &crate::Ctx<'_>, printer: &Value, expression: &Value, overrides: bool) -> Result<Value> {
    let Some(expression) = c.host.native_expression(expression)? else { return Ok(expression.clone()); };
    let (engine, _) = super::slim_pr1_render::configured(c, printer, &bela_code_printing::code::Item::Expr(expression.clone()))?;
    let result = if overrides {
        bela_code_printing::code::rust::prepare::prepare(&engine, &expression)
    } else { bela_code_printing::code::rust::prepare::rewrite_known_functions(&engine, &expression) };
    result.map(Value::Expr).map_err(|error| super::slim_pr1_render::error(c, printer, error))
}

pub static RUST_PREPARE: Op = Op::function(
    "_slim_pr1_rust_prepare", "sympy_bela._runtime._slim_pr1_rust_prepare",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any), opt("overrides", Ty::Truthy, Lit::Bool(true))], Ty::Any,
    |c, a| rust_prepare(c, &a.value(0), &a.value(1), c.host.truthy(&a.value(2))?),
).borrow_objects();

crate::register_ops! { FORTRAN_PRECEDENCE, RUST_CONDITION, RUST_PREPARE }

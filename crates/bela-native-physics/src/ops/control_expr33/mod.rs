//! Unevaluated interconnection expressions over live child protocols.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn expression(c: &Ctx<'_>, a: &Args, multiply: bool) -> Result<Value> {
    let (name, marker) = if multiply {
        ("Mul", "_series_mul33")
    } else {
        ("Add", "_parallel_add33")
    };
    // LOAD_GLOBAL precedes the generator's outer iterable evaluation.
    let function =
        base::global_value(c, "sympy.physics.control.lti", name, Value::Builtin(marker))?;
    let args = attr::get(c, &a.value(0), "args")?;
    let iterator = iter::of(c, &args)?;
    let mut values = Vec::new();
    loop {
        let next = match &iterator {
            Value::Iter(f) => (f
                .lock()
                .map_err(|_| bela_core::Error::Runtime("iterator poisoned".into()))?)(
            )?,
            _ => c.host.next_object(&iterator)?,
        };
        let Some(arg) = next else { break };
        values.push(attr::call(c, &arg, "to_expr", vec![])?);
    }
    if matches!(function,Value::Builtin(m) if m == marker) {
        let exprs = values
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(if multiply {
            c.core.mul_unevaluated(exprs)?
        } else {
            c.core.add_unevaluated(exprs)?
        }));
    }
    base::construct(
        c,
        &function,
        values,
        vec![("evaluate".into(), Value::Bool(false))],
    )
}
pub static SERIES_EXPR: Op = Op::method(
    "Series.to_expr",
    "sympy.physics.control.lti.Series.to_expr",
    "Series",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| expression(c, a, true),
)
.borrow_objects();
pub static PARALLEL_EXPR: Op = Op::method(
    "Parallel.to_expr",
    "sympy.physics.control.lti.Parallel.to_expr",
    "Parallel",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| expression(c, a, false),
)
.borrow_objects();
crate::register_ops! {SERIES_EXPR,PARALLEL_EXPR}

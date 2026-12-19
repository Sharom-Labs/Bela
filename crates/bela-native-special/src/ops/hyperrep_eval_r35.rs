//! HyperRep evaluation retains live globals, tuple equality and class calls.
use crate::object::{base, compare};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Result, Value};

const MODULE: &str = "sympy.functions.special.hyper";
pub static EVAL: Op = Op::method(
    "HyperRep.eval",
    "sympy.functions.special.hyper.HyperRep.eval",
    "HyperRep",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod()
.borrow_objects();
crate::register_ops! { EVAL }

fn unpolarify(c: &Ctx<'_>) -> Result<Value> {
    match c
        .host
        .module_namespace_value(MODULE, "unpolarify", Value::None)
    {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host
                .module_namespace_value("builtins", "unpolarify", Value::None)
        }
        Err(error) => Err(error),
    }
}
fn native_call(c: &Ctx<'_>, class: &Value, values: Vec<Value>) -> Result<Value> {
    if let Value::Class(name) = class {
        let name = name.rsplit('.').next().unwrap_or(name);
        let head = if name == "HyperRep" {
            Some(bela_core::function::FunctionHead::undefined(
                "HyperRep",
                &[],
            )?)
        } else if let Some(kind) = name.strip_prefix("HyperRep_") {
            Some(bela_simplify::hyperexpand::hyperrep_head(kind)?)
        } else {
            None
        };
        if let Some(head) = head {
            let args = values
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.apply(&head, &args)?));
        }
    }
    c.host.call_kw_preserving(class, values, vec![])
}
fn eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = a.value(0);
    let original = Value::Tuple(a.varargs.clone());
    let length = a.varargs.len().saturating_sub(1);
    let prefix = Value::Tuple(a.varargs[..length].to_vec());
    let suffix = Value::Tuple(a.varargs[length..].to_vec());
    let new = if c.host.exports_containers() {
        // Python resolves tuple, map and unpolarify before map is consumed.
        let tuple = c
            .host
            .module_value(MODULE, "tuple", Value::Builtin("tuple"))?;
        let map = c.host.module_value(MODULE, "map", Value::Builtin("map"))?;
        let function = unpolarify(c)?;
        let mapped = c
            .host
            .call_kw_preserving(&map, vec![function, prefix], vec![])?;
        let converted = c.host.call_kw_preserving(&tuple, vec![mapped], vec![])?;
        crate::raw_ops::binary(c, Arith::Add, &converted, &suffix)?
    } else {
        let operation = crate::find("unpolarify").expect("shared unpolarify");
        let mut values = Vec::new();
        for value in &a.varargs[..length] {
            values.push(c.host.call_operation(c, operation, vec![value.clone()])?);
        }
        values.extend(a.varargs[length..].iter().cloned());
        Value::Tuple(values)
    };
    if !c.truthy(&compare::rich_not_equal(c, &original, &new)?)? {
        return Ok(Value::None);
    }
    if c.host.exports_containers() {
        if let Some(result) = c
            .host
            .call_expanded(&class, vec![], &new, &Value::Dict(vec![]))?
        {
            return Ok(result);
        }
        return base::call_star(c, &class, &new, vec![]);
    }
    let Value::Tuple(values) = new else {
        unreachable!("native tuple")
    };
    native_call(c, &class, values)
}

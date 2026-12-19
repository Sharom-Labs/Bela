//! Boolean symbol discovery over live descriptors, including user overrides.
use crate::object::{attr, set, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};

crate::register_ops! { BINARY_SYMBOLS, }
pub static BINARY_SYMBOLS: Op = Op::function(
    "Boolean.binary_symbols",
    "sympy_bela._runtime.co2.logic.boolalg.Boolean.binary_symbols",
    &[pos("e", Ty::Any)],
    Ty::Any,
    |c, a| binary_symbols(c, &a.value(0)),
)
.borrow_objects();
fn instance(c: &Ctx<'_>, value: &Value, module: &str, name: &str) -> Result<bool> {
    let class = c
        .host
        .module_value(module, name, Value::Class(name.into()))?;
    c.host.instance_of(value, &class)
}
fn flag(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    let value = if matches!(value, Value::Expr(_))
        && c.host.native_attributes(value, &[&format!("is_{name}")])
    {
        super::assumptions_more7::fact(c, value, name)?
    } else {
        attr::get(c, value, &format!("is_{name}"))?
    };
    c.truthy(&value)
}
fn union(c: &Ctx<'_>, args: &Value, out: &set::State) -> Result<()> {
    let iterator = crate::object::iter::of(c, args)?;
    while let Some(value) = c.host.next_object(&iterator)? {
        if flag(c, &value, "Boolean")?
            || flag(c, &value, "Symbol")?
            || instance(c, &value, "sympy.core.relational", "Equality")?
            || instance(c, &value, "sympy.core.relational", "Unequality")?
        {
            let symbols = if !c.host.exports_containers()
                && c.host.native_attributes(&value, &["binary_symbols"])
            {
                binary_symbols(c, &value)?
            } else {
                attr::get(c, &value, "binary_symbols")?
            };
            let symbols = crate::object::iter::of(c, &symbols)?;
            while let Some(symbol) = c.host.next_object(&symbols)? {
                set::add(c, out, symbol)?;
            }
        }
    }
    Ok(())
}
fn binary_symbols(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let out = set::new(c, set::Flavor::Set)?;
    if instance(c, value, "sympy.core.symbol", "Symbol")? {
        set::add(c, &out, value.clone())?;
    } else if instance(c, value, "sympy.core.relational", "Equality")?
        || instance(c, value, "sympy.core.relational", "Unequality")?
    {
        let args = attr::get(c, value, "args")?;
        let t = Value::Expr(c.core.boolean(true));
        let f = Value::Expr(c.core.boolean(false));
        if slot::contains(c, &args, &t)? || slot::contains(c, &args, &f)? {
            for side in ["lhs", "rhs"] {
                let symbol = attr::get(c, value, side)?;
                if flag(c, &symbol, "Symbol")? {
                    set::add(c, &out, symbol)?;
                    break;
                }
            }
        }
    } else if instance(c, value, "sympy.core.relational", "Relational")? {
    } else if instance(c, value, "sympy.sets.contains", "Contains")? {
        let args = attr::get(c, value, "args")?;
        let domain = slot::get_item(c, &args, &Value::int(1))?;
        union(c, &attr::get(c, &domain, "args")?, &out)?;
    } else {
        union(c, &attr::get(c, value, "args")?, &out)?;
    }
    Ok(Value::Shared(out.object()))
}

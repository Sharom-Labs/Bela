//! Source-exact vfp_group, including its erroneous function-valued group.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const MODULE: &str = "sympy.combinatorics.fp_groups";
const MISSING: &str = "_coverage_d14_missing_global";
pub static VFP_GROUP: Op = Op::function(
    "vfp_group",
    "sympy.combinatorics.fp_groups.vfp_group",
    &[pos("fr_grpm", Ty::Any), pos("relators", Ty::Any)],
    Ty::Any,
    vfp_group,
)
.borrow_objects();
crate::register_ops! { VFP_GROUP, }
fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let missing = || Error::Name(format!("name '{name}' is not defined")).into();
    let fallback = match name {
        "FpGroup" => Value::Builtin("FpGroup"),
        "symbols" => Value::Builtin("symbols"),
        _ => Value::Builtin(MISSING),
    };
    let first = c.host.module_namespace_value(MODULE, name, fallback);
    let original = match first {
        Ok(value) if !matches!(value, Value::Builtin(MISSING)) => return Ok(value),
        Ok(_) => missing(),
        Err(error) if crate::exception_class(&error) == Some("NameError") => error,
        Err(error) => return Err(error),
    };
    match c
        .host
        .module_namespace_value("builtins", name, Value::Builtin(MISSING))
    {
        Ok(value) if !matches!(value, Value::Builtin(MISSING)) => Ok(value),
        Ok(_) => Err(original),
        Err(error) if crate::exception_class(&error) == Some("NameError") => Err(original),
        Err(error) => Err(error),
    }
}
fn vfp_group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = global(c, "FpGroup")?;
    // `fr_grpm` is deliberately unused: the source reads `symbols` instead.
    let symbols = global(c, "symbols")?;
    if matches!(constructor, Value::Builtin("FpGroup"))
        && matches!(symbols, Value::Builtin("symbols"))
    {
        // FpGroup's first read of its free group is `_generators()` ->
        // `free_group.generators`. The canonical `symbols` is a function,
        // not a free group: execute that failing read without a fake group.
        return attr::get(c, &symbols, "generators");
    }
    let group = base::construct(c, &constructor, vec![symbols, a.value(1)], vec![])?;
    let pollute = global(c, "pollute")?;
    let symbols = attr::get(c, &group, "symbols")?;
    let iterator = iter::of(c, &symbols)?;
    let mut names = vec![];
    while let Some(symbol) = c.host.next_object(&iterator)? {
        names.push(attr::get(c, &symbol, "name")?);
    }
    let generators = attr::get(c, &group, "generators")?;
    // pollute writes to its caller's caller; retain the logical helper frame.
    c.host
        .call_kw_source_frame(&pollute, vec![Value::List(names), generators], vec![])?;
    Ok(group)
}

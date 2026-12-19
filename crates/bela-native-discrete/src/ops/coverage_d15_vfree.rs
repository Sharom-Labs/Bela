//! Free-group construction with source namespace publication and live bindings.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const MODULE: &str = "sympy.combinatorics.free_groups";
const MISSING: &str = "_coverage_d15_missing_global";
// LOAD_GLOBAL uses the module dictionary, then builtins; not __getattr__.
fn global(c: &Ctx<'_>, name: &str, fallback: Value) -> Result<Value> {
    let primary = c.host.module_namespace_value(MODULE, name, fallback);
    let original = match primary {
        Ok(value) if !matches!(value, Value::Builtin(MISSING)) => return Ok(value),
        Ok(_) => bela_core::Error::Name(format!("name '{name}' is not defined")).into(),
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
pub static VFREE_GROUP: Op = Op::function(
    "vfree_group",
    "sympy.combinatorics.free_groups.vfree_group",
    &[pos("symbols", Ty::Any)],
    Ty::Any,
    vfree_group,
)
.borrow_objects();
crate::register_ops! { VFREE_GROUP, }
fn vfree_group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = global(c, "FreeGroup", Value::Builtin("FreeGroup"))?;
    let group = if matches!(constructor, Value::Builtin("FreeGroup")) {
        c.host.construct_free_group(c, a.value(0))?
    } else {
        base::construct(c, &constructor, vec![a.value(0)], vec![])?
    };
    // Resolve the callee before descriptors or iteration can replace it.
    let pollute = if c.host.exports_containers() {
        Some(global(c, "pollute", Value::Builtin(MISSING))?)
    } else {
        None
    };
    let symbols = attr::get(c, &group, "symbols")?;
    let iterator = iter::of(c, &symbols)?;
    let mut names = Vec::new();
    while let Some(symbol) = c.host.next_object(&iterator)? {
        names.push(attr::get(c, &symbol, "name")?);
    }
    let generators = attr::get(c, &group, "generators")?;
    if let Some(pollute) = pollute {
        c.host
            .call_kw_source_frame(&pollute, vec![Value::List(names), generators], vec![])?;
    } else {
        let names = names
            .iter()
            .map(|name| {
                c.string_value(name).ok_or_else(|| {
                    bela_core::Error::Unsupported(
                        "non-string pollute names require a runtime namespace".into(),
                    )
                    .into()
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let values = iter::items(c, &generators)?;
        // A standalone embedding without a namespace deliberately ignores
        // publication, using the same host service as vring/vfield.
        c.host.pollute(&names, values)?;
    }
    Ok(group)
}

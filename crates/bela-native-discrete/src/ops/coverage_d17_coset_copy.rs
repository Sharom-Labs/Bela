//! Source copy protocol, plus the same fresh-record operation for C states.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const MODULE: &str = "sympy.combinatorics.coset_table";
const MISSING: &str = "_coverage_d17_missing_global";
pub static COPY: Op = Op::method(
    "CosetTable.copy",
    "sympy.combinatorics.coset_table.CosetTable.copy",
    "CosetTable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    copy,
)
.borrow_objects();
crate::register_ops! { COPY, }

fn list_constructor(c: &Ctx<'_>) -> Result<Value> {
    let first = c
        .host
        .module_namespace_value(MODULE, "list", Value::Builtin(MISSING));
    let original = match first {
        Ok(value) if !matches!(value, Value::Builtin(MISSING)) => return Ok(value),
        Ok(_) => Error::Name("name 'list' is not defined".into()).into(),
        Err(error) if crate::exception_class(&error) == Some("NameError") => error,
        Err(error) => return Err(error),
    };
    match c
        .host
        .module_namespace_value("builtins", "list", Value::Builtin("list"))
    {
        Ok(value) => Ok(value),
        Err(error) if crate::exception_class(&error) == Some("NameError") => Err(original),
        Err(error) => Err(error),
    }
}
fn copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !c.host.exports_containers()
        && let Some(object) = c.host.shared_object(&this)?
        && let Some(state) = object.typed::<bela_combinatorics::coset_table::CosetTable>()
    {
        return Ok(Value::Shared(crate::coset::source_copy(&state)?.object()));
    }
    // Capture the constructor before evaluating its arguments.
    let class = attr::get(c, &this, "__class__")?;
    let group = attr::get(c, &this, "fp_group")?;
    let subgroup = attr::get(c, &this, "subgroup")?;
    let result = base::construct(c, &class, vec![group, subgroup], vec![])?;
    let table = attr::get(c, &this, "table")?;
    let rows = iter::of(c, &table)?;
    let mut copies = vec![];
    while let Some(row) = c.host.next_object(&rows)? {
        copies.push(base::construct(
            c,
            &list_constructor(c)?,
            vec![row],
            vec![],
        )?);
    }
    attr::set(c, &result, "table", Value::List(copies))?;
    for field in ["p", "deduction_stack"] {
        // LOAD_GLOBAL list precedes the receiver's field lookup.
        let constructor = list_constructor(c)?;
        let value = attr::get(c, &this, field)?;
        let value = base::construct(c, &constructor, vec![value], vec![])?;
        attr::set(c, &result, field, value)?;
    }
    Ok(result)
}

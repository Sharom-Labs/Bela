//! Ordered implementation-namespace traversal, retaining the caller's real
//! callable and dictionary objects. No implementation is reconstructed by name.
use super::protocol::*;
use crate::object::attr;
use crate::{Ctx, Result, Value};
use bela_core::hash::ExprSet;
fn visit(c: &Ctx<'_>, n: &Names, function_class: &Value, expr: &Value, ns: &Value, seen: &mut ExprSet) -> Result<()> {
    // A shared subexpression has the same functions wherever it occurs.
    if let Some(e) = c.host.native_expression(expr)?
        && !seen.insert(e)
    {
        return Ok(());
    }
    bela_core::recursion::light(|| visit_in(c, n, function_class, expr, ns, seen))?
}

fn visit_in(
    c: &Ctx<'_>,
    n: &Names,
    function_class: &Value,
    expr: &Value,
    ns: &Value,
    seen: &mut ExprSet,
) -> Result<()> {
    if attr::has(c, expr, "__getitem__")? && n.iterable(c, expr)? && !n.basic(c, expr)? {
        let it = c.host.iterator(expr)?;
        while let Some(value) = c.host.next_object(&it)? {
            visit(c, n, function_class, &value, ns, seen)?;
        }
        return Ok(());
    }
    if kind(c, expr, "dict")? {
        let it = n.dict_iter(c, expr)?.expect("dictionary storage");
        while let Some(pair) = c.host.next_object(&it)? {
            let pair = c.host.tuple_items(&pair)?;
            visit(c, n, function_class, &pair[0], ns, seen)?;
            visit(c, n, function_class, &pair[1], ns, seen)?;
        }
        return Ok(());
    }
    if let Some(function) = c.host.optional_attribute(expr, "func")?
        && c.host.instance_of(&function, function_class)?
        && let Some(imp) = c.host.optional_attribute(&function, "_imp_")?
        && !nil(c, &imp)
    {
        let name = attr::get(c, &function, "__name__")?;
        // Builtin storage lookup bypasses dict-subclass overrides, just as
        // PyDict::get_item did; rich inequality still uses the real objects.
        let missing = if c.host.exports_containers() {
            c.host.list_value(&Value::List(vec![]))?
        } else {
            Value::Shared(crate::object::list::new(vec![]).object())
        };
        let value = builtin_call(
            c,
            "dict",
            "get",
            vec![ns.clone(), name.clone(), missing.clone()],
        )?;
        let old = (!c.host.same_object(&value, &missing)).then_some(value);
        if let Some(old) = old
            && c.truthy(&crate::object::compare::rich_not_equal(c, &old, &imp)?)?
        {
            return Err(bela_core::Error::InvalidArgument(format!(
                "We found more than one implementation with name \"{}\"",
                c.host.to_str(&name)?
            ))
            .into());
        }
        // PyDict::set_item bypasses overrides too.
        if let Some(state) = crate::object::dict::of(ns) {
            crate::object::dict::set_item(c, &state, name, imp)?;
        } else {
            builtin_call(c, "dict", "__setitem__", vec![ns.clone(), name, imp])?;
        }
    }
    if let Some(args) = c.host.optional_attribute(expr, "args")?
        && let Ok(it) = c.host.iterator(&args)
    {
        while let Some(value) = c.host.next_object(&it)? {
            visit(c, n, function_class, &value, ns, seen)?;
        }
    }
    Ok(())
}
pub fn namespace(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let given = a.value(1);
    let ns = if nil(c, &given) {
        dictionary(c)?
    } else {
        given
    };
    let bindings = a.value(2);
    let (n, class) = if nil(c, &bindings) {
        (
            Names::new(c)?,
            source_class(c, "sympy.core", "FunctionClass")?,
        )
    } else {
        let b = c.host.tuple_items(&bindings)?;
        if b.len() != 9 {
            return Err(
                bela_core::Error::Type("expected nine captured runtime bindings".into()).into(),
            );
        }
        let mut n = Names::captured(&b[..7]);
        n.storage_iter = Some(b[8].clone());
        (n, b[7].clone())
    };
    visit(c, &n, &class, &a.value(0), &ns, &mut ExprSet::default())?;
    Ok(ns)
}

//! Recursive strategy trees preserve live mappings, classes and callbacks.
use crate::object::{base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};

const MODULE: &str = "sympy.strategies.tree";
pub static TREEAPPLY: Op = Op::function(
    "treeapply",
    "sympy.strategies.tree.treeapply",
    &[
        pos("tree", Ty::Any),
        pos("join", Ty::Any),
        opt("leaf", Ty::Any, Lit::Captured(MODULE, "identity")),
    ],
    Ty::Any,
    |c, a| {
        // Python may already have captured its actual function object. The
        // native host must not call that object for an omitted argument.
        let leaf = if !c.host.exports_containers() && a.given(2).is_none() {
            Value::Builtin("identity")
        } else {
            a.value(2)
        };
        apply(c, &a.value(0), &a.value(1), &leaf)
    },
)
.borrow_objects();
crate::register_ops! { TREEAPPLY }

fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    match c.host.module_namespace_value(MODULE, name, Value::None) {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host.module_namespace_value("builtins", name, Value::None)
        }
        Err(error) => Err(error),
    }
}
fn apply(c: &Ctx<'_>, tree: &Value, join: &Value, leaf: &Value) -> Result<Value> {
    bela_core::recursion::nested(|| apply_inner(c, tree, join, leaf))?
}
fn apply_inner(c: &Ctx<'_>, tree: &Value, join: &Value, leaf: &Value) -> Result<Value> {
    c.host.check_runtime_signals()?;
    let hosted = c.host.exports_containers();
    let classes = iter::of(c, join)?;
    while let Some(class) = c.host.next_object(&classes)? {
        let matches = if hosted {
            let function =
                c.host
                    .module_value(MODULE, "isinstance", Value::Builtin("isinstance"))?;
            c.truthy(&c.host.call_kw_preserving(
                &function,
                vec![tree.clone(), class.clone()],
                vec![],
            )?)?
        } else {
            c.host.instance_of(tree, &class)?
        };
        if !matches {
            continue;
        }
        // Source resolves the combining callable before partial/map or child iteration.
        let combine = slot::get_item(c, join, &class)?;
        if hosted {
            let map = c.host.module_value(MODULE, "map", Value::Builtin("map"))?;
            let partial = global(c, "partial")?;
            let recurse = global(c, "treeapply")?;
            let recurse = c.host.call_kw_preserving(
                &partial,
                vec![recurse],
                vec![("join".into(), join.clone()), ("leaf".into(), leaf.clone())],
            )?;
            let mapped = c
                .host
                .call_kw_preserving(&map, vec![recurse, tree.clone()], vec![])?;
            if let Some(result) =
                c.host
                    .call_expanded(&combine, vec![], &mapped, &Value::Dict(vec![]))?
            {
                return Ok(result);
            }
            return base::call_star(c, &combine, &mapped, vec![]);
        }
        let children = iter::of(c, tree)?;
        let mut args = Vec::new();
        while let Some(child) = c.host.next_object(&children)? {
            args.push(apply(c, &child, join, leaf)?);
        }
        return c.host.call_kw_preserving(&combine, args, vec![]);
    }
    if matches!(leaf, Value::Builtin("identity")) {
        return Ok(tree.clone());
    }
    c.host.call_kw_preserving(leaf, vec![tree.clone()], vec![])
}

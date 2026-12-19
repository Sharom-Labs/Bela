//! Flatten one level through live class equality, list and constructor protocols.
use crate::Value;
use crate::object::{attr, base, compare, iter, list};
use crate::op::{BindPolicy, Lit, Op, Ty, opt, pos};

const MODULE: &str = "sympy.strategies.rl";
pub static FLATTEN: Op = Op::function(
    "rl.flatten",
    "sympy.strategies.rl.flatten",
    &[
        pos("expr", Ty::Any),
        opt("new", Ty::Any, Lit::Captured(MODULE, "new")),
    ],
    Ty::Any,
    |c, a| {
        let expr = a.value(0);
        let class = attr::get(c, &expr, "__class__")?;
        let arguments = Value::Shared(list::new(vec![]).object());
        let iterator = iter::of(c, &attr::get(c, &expr, "args")?)?;
        // Python's loop variable keeps its last value until frame teardown.
        // It also holds the preceding value during the next iterator callback.
        let mut last = None;
        while let Some(next) = c.host.next_object(&iterator)? {
            drop(last.replace(next));
            let arg = last.as_ref().expect("assigned loop variable");
            let child_class = attr::get(c, arg, "__class__")?;
            let equal = compare::rich_equal(c, &child_class, &class)?;
            drop(child_class);
            let splice = c.truthy(&equal)?;
            drop(equal);
            if splice {
                // A real list.extend retains Python's iterator/length-hint
                // order and exceptions, rather than manually collecting items.
                attr::call(c, &arguments, "extend", vec![attr::get(c, arg, "args")?])?;
            } else {
                attr::call(c, &arguments, "append", vec![arg.clone()])?;
            }
        }
        drop(iterator);
        let constructor = a.value(1);
        // The second class read is intentional: traversal may have changed it.
        let output_class = attr::get(c, &expr, "__class__")?;
        if let Some(result) = c.host.call_expanded(
            &constructor,
            vec![output_class.clone()],
            &arguments,
            &Value::Dict(vec![]),
        )? {
            return Ok(result);
        }
        let mut positional = vec![output_class];
        positional.extend(base::star_items(c, &constructor, &arguments)?);
        c.host.call_kw_preserving(&constructor, positional, vec![])
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("flatten"),
});
crate::register_ops! { FLATTEN }

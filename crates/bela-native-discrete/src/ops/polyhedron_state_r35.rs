//! Live Polyhedron state operations, shared by both adapters.
use crate::object::{attr, compare, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static RESET: Op = Op::method(
    "Polyhedron.reset",
    "sympy.combinatorics.polyhedron.Polyhedron.reset",
    "Polyhedron",
    &[pos("self", Ty::Any)],
    Ty::Any,
    reset,
)
.borrow_objects();
crate::register_ops! { RESET, ROTATE }

fn reset(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let arguments = attr::get(c, &receiver, "args")?;
    let corners = slot::get_item(c, &arguments, &Value::int(0))?;
    attr::set(c, &receiver, "_corners", corners)?;
    Ok(Value::None)
}
const MODULE: &str = "sympy.combinatorics.polyhedron";
pub static ROTATE: Op = Op::method(
    "Polyhedron.rotate",
    "sympy.combinatorics.polyhedron.Polyhedron.rotate",
    "Polyhedron",
    &[pos("self", Ty::Any), pos("perm", Ty::Any)],
    Ty::Any,
    rotate,
)
.borrow_objects();

fn builtin(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let function = c.host.module_value(MODULE, name, Value::Builtin(name))?;
    c.host.call_kw_preserving(&function, args, vec![])
}
fn rotate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let mut perm = a.value(1);
    let hosted = c.host.exports_containers();
    let instance_function = if hosted {
        Some(
            c.host
                .module_value(MODULE, "isinstance", Value::Builtin("isinstance"))?,
        )
    } else {
        None
    };
    let fallback = Value::Class("sympy.combinatorics.permutations.Permutation".into());
    let class = if hosted {
        match c.host.module_namespace_value(MODULE, "Perm", fallback) {
            Ok(class) => class,
            Err(error)
                if c.host
                    .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
            {
                c.host
                    .module_namespace_value("builtins", "Perm", Value::None)?
            }
            Err(error) => return Err(error),
        }
    } else {
        fallback
    };
    let is_perm = if let Some(function) = instance_function {
        c.truthy(
            &c.host
                .call_kw_preserving(&function, vec![perm.clone(), class], vec![])?,
        )?
    } else {
        c.host.instance_of(&perm, &class)?
    };
    if !is_perm {
        let group = attr::get(c, &receiver, "pgroup")?;
        perm = slot::get_item(c, &group, &perm)?;
    } else {
        let size = attr::get(c, &perm, "size")?;
        let expected = attr::get(c, &receiver, "size")?;
        if c.truthy(&compare::rich_not_equal(c, &size, &expected)?)? {
            return Err(crate::ops::combinatorics::support::value_error(
                "Polyhedron and Permutation sizes differ.",
            ));
        }
    }
    let array = attr::get(c, &perm, "array_form")?;
    // range is loaded before len, and corners is loaded anew on each iteration.
    let range = if hosted {
        Some(
            c.host
                .module_value(MODULE, "range", Value::Builtin("range"))?,
        )
    } else {
        None
    };
    let len = if hosted {
        Some(c.host.module_value(MODULE, "len", Value::Builtin("len"))?)
    } else {
        None
    };
    let initial = attr::get(c, &receiver, "corners")?;
    let indices = if let (Some(range), Some(len)) = (range, len) {
        let size = c.host.call_kw_preserving(&len, vec![initial], vec![])?;
        let indices = c.host.call_kw_preserving(&range, vec![size], vec![])?;
        indices
    } else {
        Value::Tuple(
            (0..slot::len(c, &initial)?)
                .map(|i| Value::int(i as i64))
                .collect(),
        )
    };
    let iterator = c.host.iterator(&indices)?;
    let mut corners = Vec::new();
    while let Some(index) = c.host.next_object(&iterator)? {
        let current = attr::get(c, &receiver, "corners")?;
        let index = slot::get_item(c, &array, &index)?;
        corners.push(slot::get_item(c, &current, &index)?);
    }
    let corners = if hosted {
        builtin(c, "tuple", vec![Value::List(corners)])?
    } else {
        Value::Tuple(corners)
    };
    attr::set(c, &receiver, "_corners", corners)?;
    Ok(Value::None)
}

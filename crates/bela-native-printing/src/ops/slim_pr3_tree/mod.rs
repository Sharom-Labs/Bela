//! Live tree traversal; layout belongs to bela-printing.
use super::slim_pr3_support::*;
use crate::object::sort;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

fn print_node(c: &Ctx<'_>, node: &Value, assumptions: bool) -> Result<String> {
    let mut text = bela_printing::slim_pr3::tree_node(&class_name(c, node)?, &c.host.to_str(node)?);
    if assumptions {
        let d = get(c, node, "_assumptions")?;
        if c.host.truthy(&d)? {
            let keys = sort::sorted(c, &d, None, None)?;
            for key in items(c, &keys)? {
                let value = item(c, &d, &key)?;
                if !c.host.same_object(&value, &Value::None) {
                    text.push_str(&format!("{}: {}\n", c.host.to_str(&key)?, c.host.to_str(&value)?));
                }
            }
        }
    }
    Ok(text)
}
fn tree(c: &Ctx<'_>, node: &Value, assumptions: bool) -> Result<String> {
    let args = get(c, node, "args")?;
    let iterator = c.host.iterator(&args)?;
    let mut subtrees = Vec::new();
    while let Some(arg) = c.host.next_object(&iterator)? {
        subtrees.push(tree(c, &arg, assumptions)?);
    }
    Ok(print_node(c, node, assumptions)? + &super::tree_layout8::layout_texts(&subtrees))
}
fn node_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&print_node(c, &a.value(0), boolean(c, &a.value(1), "assumptions")?)?))
}
fn tree_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&tree(c, &a.value(0), boolean(c, &a.value(1), "assumptions")?)?))
}
pub static NODE: Op = Op::function("slim_pr3_tree_node", "sympy_bela._runtime.slim_pr3_tree_node", &[pos("node", Ty::Any), pos("assumptions", Ty::Any)], Ty::Str, node_op).borrow_objects();
pub static TREE: Op = Op::function("slim_pr3_tree", "sympy_bela._runtime.slim_pr3_tree", &[pos("node", Ty::Any), pos("assumptions", Ty::Any)], Ty::Str, tree_op).borrow_objects();
crate::register_ops! { NODE, TREE, }

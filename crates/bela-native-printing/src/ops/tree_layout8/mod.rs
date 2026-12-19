//! Tree branch layout over native text and genuine sequence/string protocols.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

fn slice(c: &Ctx<'_>, v: &Value, start: Value, stop: Value) -> Result<Value> {
    c.host.item_object(
        c,
        v,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start,
            stop,
            step: Value::None,
            original: None,
        })),
    )
}
fn indent_text(out: &mut String, text: &str, last: bool) {
    let mut lines = text.split('\n');
    out.push_str("+-");
    out.push_str(lines.next().unwrap_or(""));
    out.push('\n');
    for line in lines.filter(|line| !line.is_empty()) {
        out.push_str(if last { "  " } else { "| " });
        out.push_str(line);
        out.push('\n');
    }
}
fn indent(c: &Ctx<'_>, out: &mut String, v: &Value, last: bool) -> Result<()> {
    if let Value::Str(text) = v {
        indent_text(out, text, last);
        return Ok(());
    }
    let parts = if matches!(v, Value::Foreign(_)) {
        c.host
            .call_method(v, "split", vec![Value::str("\n")], vec![])?
    } else {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'split'",
            c.host.type_name(v)
        ))
        .into());
    };
    let first = c.host.item_object(c, &parts, &Value::int(0))?;
    out.push_str("+-");
    out.push_str(&c.host.to_str(&first)?);
    out.push('\n');
    let tail = slice(c, &parts, Value::int(1), Value::None)?;
    let iterator = c.host.iterator(&tail)?;
    while let Some(line) = c.host.next_item(&iterator)? {
        if c.host.eq(&line, &Value::str(""))? {
            continue;
        }
        out.push_str(if last { "  " } else { "| " });
        out.push_str(&c.host.to_str(&line)?);
        out.push('\n');
    }
    Ok(())
}
fn pprint_nodes(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let nodes = a.value(0);
    let mut out = String::new();
    if let Some(values) = c.host.scalar_sequence(&nodes)? {
        for (i, value) in values.iter().enumerate() {
            indent(c, &mut out, value, i + 1 == values.len())?;
        }
        return Ok(Value::str(&out));
    }
    if !c.truthy(&nodes)? {
        return Ok(Value::str(""));
    }
    let prefix = slice(c, &nodes, Value::None, Value::int(-1))?;
    let iterator = c.host.iterator(&prefix)?;
    while let Some(value) = c.host.next_item(&iterator)? {
        indent(c, &mut out, &value, false)?;
    }
    let last = c.host.item_object(c, &nodes, &Value::int(-1))?;
    indent(c, &mut out, &last, true)?;
    Ok(Value::str(&out))
}
pub static PPRINT_NODES: Op = Op::function(
    "pprint_nodes",
    "sympy.printing.tree.pprint_nodes",
    &[pos("subtrees", Ty::Any)],
    Ty::Any,
    pprint_nodes,
)
.borrow_objects();
crate::register_ops! { PPRINT_NODES, }

/// Text branch layout, also used by the still-unmigrated tree traversal.
pub fn layout_texts(subtrees: &[String]) -> String {
    let mut out = String::new();
    for (index, text) in subtrees.iter().enumerate() {
        indent_text(&mut out, text, index + 1 == subtrees.len());
    }
    out
}

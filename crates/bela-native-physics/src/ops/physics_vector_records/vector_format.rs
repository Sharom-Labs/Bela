//! Source-compatible Vector text and pretty composition.
use super::kinematics::item;
use crate::object::{attr, base, dict, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};

fn equals(c: &Ctx<'_>, value: &Value, integer: i64) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", value, &Value::int(integer))?)
}
fn trim(text: String) -> String {
    text.strip_prefix(" + ")
        .or_else(|| text.strip_prefix(' '))
        .unwrap_or(&text)
        .into()
}
pub fn format(
    c: &Ctx<'_>,
    this: &Value,
    printer: &Value,
    latex: bool,
    order: bool,
) -> Result<Value> {
    let args = attr::get(c, this, "args")?;
    if c.host.len_object(&args)? == 0 {
        return Ok(Value::str(if latex || order { "0" } else { "" }));
    }
    let mut entries = iter::items(c, &args)?;
    if !latex && order && entries.len() > 1 {
        let components = dict::new(dict::Flavor::Dict);
        for pair in &entries {
            dict::set_item(c, &components, item(c, pair, 1)?, item(c, pair, 0)?)?;
        }
        let mut keys = Vec::new();
        for (key, _) in dict::items(c, &components)? {
            let index = c.index(&attr::get(c, &key, "index")?, "index")?;
            keys.push((index, key));
        }
        keys.sort_by_key(|(index, _)| *index);
        entries.clear();
        for (_, key) in keys {
            let value = dict::get_item(c, &components, &key)?;
            entries.push(Value::Tuple(vec![value, key]));
        }
    }
    let mut text = String::new();
    for pair in entries {
        for j in 0..3 {
            let value = item(c, &item(c, &pair, 0)?, j)?;
            let frame = item(c, &pair, 1)?;
            let labels = attr::get(c, &frame, if latex { "latex_vecs" } else { "str_vecs" })?;
            let label = c.string(&item(c, &labels, j)?, "basis label")?;
            if equals(c, &value, 1)? {
                text.push_str(&format!(" + {label}"));
            } else if equals(c, &value, -1)? {
                text.push_str(&format!(" - {label}"));
            } else if !equals(c, &value, 0)? {
                let printed = attr::call(c, printer, "_print", vec![value.clone()])?;
                let mut coefficient = c.string(&printed, "coefficient")?;
                if c.truthy(&attr::get(c, &value, "is_Add")?)? {
                    coefficient = format!("({coefficient})");
                }
                let sign = if coefficient.starts_with('-') {
                    coefficient.remove(0);
                    " - "
                } else {
                    " + "
                };
                text.push_str(sign);
                text.push_str(&coefficient);
                if !latex {
                    text.push('*');
                }
                text.push_str(&label);
            }
        }
    }
    Ok(Value::str(&trim(text)))
}
pub fn pretty(c: &Ctx<'_>, this: &Value, printer: &Value) -> Result<Value> {
    let class = base::global_value(
        c,
        "sympy.printing.pretty.stringpict",
        "prettyForm",
        Value::Builtin("prettyForm"),
    )?;
    let mut terms = Vec::new();
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(pair) = c.host.next_object(&cursor)? {
        for i in 0..3 {
            let value = item(c, &item(c, &pair, 0)?, i)?;
            let frame = item(c, &pair, 1)?;
            let label = item(c, &attr::get(c, &frame, "pretty_vecs")?, i)?;
            if equals(c, &value, 0)? {
                continue;
            }
            if equals(c, &value, 1)? {
                terms.push(base::construct(c, &class, vec![label], vec![])?);
            } else if equals(c, &value, -1)? {
                let negative = base::construct(c, &class, vec![Value::str("-1")], vec![])?;
                let label = base::construct(c, &class, vec![label], vec![])?;
                terms.push(raw_ops::binary(c, Arith::Mul, &negative, &label)?);
            } else {
                let mut a = attr::call(c, printer, "_print", vec![value.clone()])?;
                let b = attr::call(c, printer, "_print", vec![label])?;
                if c.truthy(&attr::get(c, &value, "is_Add")?)? {
                    let parens = attr::call(c, &a, "parens", vec![])?;
                    a = base::construct(c, &class, c.host.tuple_items(&parens)?, vec![])?;
                }
                let sequence = Value::Shared(list::new(vec![a, b]).object());
                terms.push(attr::call_kw(
                    c,
                    printer,
                    "_print_seq",
                    vec![sequence],
                    vec![("delimiter".into(), Value::str(" "))],
                )?);
            }
        }
    }
    if terms.is_empty() {
        base::construct(c, &class, vec![Value::str("0")], vec![])
    } else {
        let add = attr::get(c, &class, "__add__")?;
        base::construct(c, &add, terms, vec![])
    }
}
pub static STR: Op = Op::method(
    "PhysicsVector._sympystr",
    "sympy.physics.vector.vector.Vector._sympystr",
    "PhysicsVector",
    &[
        pos("self", Ty::Any),
        pos("printer", Ty::Any),
        opt("order", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| format(c, &a.value(0), &a.value(1), false, a.truthy(c, 2)?),
)
.source_frame();
pub static LATEX: Op = Op::method(
    "PhysicsVector._latex",
    "sympy.physics.vector.vector.Vector._latex",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| format(c, &a.value(0), &a.value(1), true, false),
)
.source_frame();
pub static PRETTY: Op = Op::method(
    "PhysicsVector._pretty",
    "sympy.physics.vector.vector.Vector._pretty",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| pretty(c, &a.value(0), &a.value(1)),
)
.source_frame();
crate::register_ops! { STR, LATEX, PRETTY, }

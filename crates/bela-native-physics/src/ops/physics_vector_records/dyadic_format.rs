//! Ordered Dyadic text and LaTeX composition.
use super::kinematics::item;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_printing::pretty::dyadic::{DyadicPrettyTerm, dyadic_pretty};

fn equals(c: &Ctx<'_>, value: &Value, integer: i64) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", value, &Value::int(integer))?)
}
pub fn format(c: &Ctx<'_>, this: &Value, printer: &Value, latex: bool) -> Result<Value> {
    let mut out = String::new();
    let add = base::global_value(c, "sympy", "Add", Value::Class("Add".into()))?;
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor)? {
        let coefficient = item(c, &term, 0)?;
        let left = attr::call(c, printer, "_print", vec![item(c, &term, 1)?])?;
        let left = c.string(&left, "left dyadic factor")?;
        let right = attr::call(c, printer, "_print", vec![item(c, &term, 2)?])?;
        let right = c.string(&right, "right dyadic factor")?;
        let unit = if latex {
            format!("{left}\\otimes {right}")
        } else {
            format!("({left}|{right})")
        };
        if equals(c, &coefficient, 1)? {
            out.push_str(&format!(" + {unit}"));
        } else if equals(c, &coefficient, -1)? {
            out.push_str(&format!(" - {unit}"));
        } else if !equals(c, &coefficient, 0)? {
            let printed = attr::call(c, printer, "_print", vec![coefficient.clone()])?;
            let mut text = c.string(&printed, "dyadic coefficient")?;
            if c.host.instance_of(&coefficient, &add)? {
                text = format!("({text})");
            }
            let sign = if text.starts_with('-') {
                text.remove(0);
                " - "
            } else {
                " + "
            };
            out.push_str(&format!(
                "{sign}{text}{}{unit}",
                if latex { "" } else { "*" }
            ));
        }
    }
    if out.is_empty() {
        return Ok(Value::str("0"));
    }
    let text = out
        .strip_prefix(" + ")
        .or_else(|| out.strip_prefix(' '))
        .unwrap_or(&out);
    Ok(Value::str(text))
}
pub static STR: Op = Op::method(
    "PhysicsDyadic._sympystr",
    "sympy.physics.vector.dyadic.Dyadic._sympystr",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| format(c, &a.value(0), &a.value(1), false),
)
.source_frame();
pub static LATEX: Op = Op::method(
    "PhysicsDyadic._latex",
    "sympy.physics.vector.dyadic.Dyadic._latex",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| format(c, &a.value(0), &a.value(1), true),
)
.source_frame();

pub fn pretty(c: &Ctx<'_>, this: &Value, printer: &Value) -> Result<Value> {
    let unicode = c.truthy(&attr::get(c, printer, "_use_unicode")?)?;
    let mut terms = Vec::new();
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor)? {
        let coefficient = c.convert(&item(c, &term, 0)?)?;
        let left = attr::call(c, printer, "_print", vec![item(c, &term, 1)?])?;
        let left = c.host.pretty_picture(&left)?.into_inner();
        let right = attr::call(c, printer, "_print", vec![item(c, &term, 2)?])?;
        let right = c.host.pretty_picture(&right)?.into_inner();
        terms.push(DyadicPrettyTerm {
            coefficient,
            left,
            right,
        });
    }
    let picture = dyadic_pretty(&terms, unicode, |coefficient| -> Result<_> {
        let printed = attr::call(c, printer, "_print", vec![Value::Expr(coefficient.clone())])?;
        c.host
            .pretty_picture(&printed)
            .map(|value| value.into_inner())
    })?;
    Ok(Value::str(&picture.joined()))
}
pub static PRETTY: Op = Op::function(
    "_slim_ph4_dyadic_pretty",
    "sympy_bela._sympy_bela._slim_ph4_dyadic_pretty",
    &[pos("self", Ty::Any), pos("printer", Ty::Any)],
    Ty::Any,
    |c, a| pretty(c, &a.value(0), &a.value(1)),
)
.borrow_objects();

crate::register_ops! { STR, LATEX, PRETTY, }

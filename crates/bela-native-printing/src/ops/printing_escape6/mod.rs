//! Plaintext LaTeX escaping; runtime calls are only string-like data protocols.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

fn escape(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut text = a.value(0);
    if let Some(Value::Str(s)) = c.host.primitive_value(&text)? {
        let escaped = bela_printing::latex::latex_escape(&s);
        return Ok(if escaped == *s {
            text
        } else {
            Value::Str(escaped.into())
        });
    }
    // A string-like user object may replace its own .replace implementation,
    // return another such object, or raise. Preserve that protocol and identity.
    for (old, new) in [
        ("\\", "\\textbackslash"),
        ("&", "\\&"),
        ("%", "\\%"),
        ("$", "\\$"),
        ("#", "\\#"),
        ("_", "\\_"),
        ("{", "\\{"),
        ("}", "\\}"),
        ("~", "\\textasciitilde"),
        ("^", "\\textasciicircum"),
    ] {
        if let Some(Value::Str(s)) = c.host.primitive_value(&text)? {
            text = Value::Str(s.replace(old, new).into());
        } else {
            let method = c.host.get_method(&text, "replace")?;
            if method.is_none() {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'replace'",
                    c.host.type_name(&text)
                ))
                .into());
            }
            text = c.host.call_object(
                &method,
                vec![Value::Str(old.into()), Value::Str(new.into())],
            )?;
        }
    }
    Ok(text)
}

pub static LATEX_ESCAPE: Op = Op::function(
    "latex_escape",
    "sympy.printing.latex.latex_escape",
    &[pos("s", Ty::Any)],
    Ty::Any,
    escape,
)
.borrow_objects();

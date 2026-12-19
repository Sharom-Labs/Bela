//! `kernS`'s existing textual kern insertion and shared sympification bridge.
use crate::bind::Args;
use crate::context::{Ctx, SympifyOptions};
use crate::error::{NativeError, Result};
use crate::object::{attr, base, copy, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

pub static KERN_S: Op = Op::function(
    "kernS",
    "sympy.core.sympify.kernS",
    &[pos("s", Ty::Any)],
    Ty::Any,
    kern_s,
)
.borrow_objects();

fn unmatched() -> NativeError {
    NativeError::Sympify {
        value: Value::str("unmatched left parenthesis"),
        message: "SympifyError: 'unmatched left parenthesis'".into(),
    }
}
fn parse(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    c.host
        .sympify_with(c.core, value, &SympifyOptions::default())
}
fn contains(c: &Ctx<'_>, input: &Value, text: &str) -> Result<bool> {
    slot::contains(c, input, &Value::str(text)).map_err(|error| match error {
        NativeError::Core(bela_core::Error::Type(message))
            if bela_core::cpython::minor() >= 14
                && message.starts_with("argument of type ")
                && message.ends_with(" is not iterable") =>
        {
            bela_core::Error::Type(
                message.replace(" is not iterable", " is not a container or iterable"),
            )
            .into()
        }
        error => error,
    })
}
fn kern_s(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = copy::adopt_snapshot(c, a.value(0))?;
    let Some(source) = c.string_value(&input) else {
        let quoted = contains(c, &input, "\"")? || contains(c, &input, "'")?;
        if contains(c, &input, "(")? && !quoted {
            let left = count(c, &input, "(")?;
            let right = count(c, &input, ")")?;
            if !c.host.eq(&left, &right)? {
                return Err(unmatched());
            }
            let split = attr::get(c, &input, "split")?;
            base::construct(c, &split, vec![], vec![])?;
        }
        return parse(c, &input);
    };
    let mut text = source;
    let mut original = text.clone();
    let mut kern = String::new();
    let mut hit = false;
    let quoted = text.contains('"') || text.contains('\'');
    if text.contains('(') && !quoted {
        if text.matches('(').count() != text.matches(')').count() {
            return Err(unmatched());
        }
        text.retain(|ch| !(ch.is_whitespace() || ('\x1c'..='\x1f').contains(&ch)));
        original = text.clone();
        text = text.replace("*(", "* *(").replace("** *", "**");
        let target: Vec<char> = "-( *(".chars().collect();
        let mut chars: Vec<char> = text.replace("-(", "-( *(").chars().collect();
        let (mut from, mut nest) = (0, 0i64);
        while let Some(j) = find(&chars, &target, from) {
            let mut k = j + target.len() - 1;
            loop {
                if k >= chars.len() {
                    k = chars.len() - 1;
                    break;
                }
                match chars[k] {
                    '(' => nest += 1,
                    ')' => nest -= 1,
                    _ => {}
                }
                if nest == 0 {
                    break;
                }
                k += 1;
            }
            chars.insert(k, ')');
            from = k + 2;
        }
        text = chars.into_iter().collect();
        if text.contains(' ') {
            kern.push('_');
            let mut extra = (b'a'..=b'z').chain(b'A'..=b'Z').chain(b'0'..=b'9').cycle();
            while text.contains(&kern) {
                kern.push(char::from(extra.next().expect("endless cycle")));
            }
            text = text.replace(' ', &kern);
            hit = text.contains(&kern);
        }
    }
    let expr = match parse(c, &Value::str(&text)) {
        Err(e)
            if hit
                && (crate::exception_class(&e) == Some("TypeError")
                    || c.host
                        .exception_matches(&e, &Value::Class("builtins.TypeError".into()))?) =>
        {
            hit = false;
            parse(c, &Value::str(&original))?
        }
        result => result?,
    };
    if !hit {
        return Ok(expr);
    }
    let replacement = Value::Dict(vec![(Value::Expr(c.core.symbol(&kern)), Value::int(1))]);
    clear(c, expr, &replacement)
}
fn count(c: &Ctx<'_>, input: &Value, text: &str) -> Result<Value> {
    match attr::get(c, input, "count") {
        Ok(method) => base::construct(c, &method, vec![Value::str(text)], vec![]),
        Err(error)
            if c.host.is_attribute_error(&error)
                && matches!(c.host.type_name(input).as_str(), "list" | "tuple") =>
        {
            // Native literal containers have iteration but do not expose all
            // builtin methods. This is the same equality-based count; hosted
            // descriptors above retain overrides and callback identity.
            let iterator = iter::of(c, input)?;
            let mut total = 0;
            while let Some(value) = c.host.next_object(&iterator)? {
                if c.host.eq(&value, &Value::str(text))? {
                    total += 1;
                }
            }
            Ok(Value::int(total))
        }
        Err(error) => Err(error),
    }
}
fn find(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    (from..=hay.len().checked_sub(needle.len())?).find(|&j| hay[j..j + needle.len()] == *needle)
}
fn clear(c: &Ctx<'_>, value: Value, replacement: &Value) -> Result<Value> {
    let kind = c.host.type_name(&value);
    if matches!(kind.as_str(), "list" | "tuple" | "set") {
        let values = iter::items(c, &value)?
            .into_iter()
            .map(|v| clear(c, v, replacement))
            .collect::<Result<Vec<_>>>()?;
        return Ok(match kind.as_str() {
            "list" => Value::List(values),
            "tuple" => Value::Tuple(values),
            _ => Value::Set(values),
        });
    }
    match attr::get(c, &value, "subs") {
        Ok(method) => base::construct(
            c,
            &method,
            vec![replacement.clone()],
            vec![("hack2".into(), Value::Bool(true))],
        ),
        Err(e) if c.host.is_attribute_error(&e) => Ok(value),
        Err(e) => Err(e),
    }
}
crate::register_ops! { KERN_S, }

//! The text helpers of `sympy.utilities.misc` (`ordinal`, `as_int`,
//! `func_name`, `replace`, `translate`, `strlines`, `rawlines`) and the
//! plain string functions of `sympy.utilities.source` and
//! `sympy.utilities.mathml`.

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use bela_core::Error;

use crate::bind::Args;
use crate::context::readers::{int_val, len, list, text, type_error, value_error};
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::integer_input::as_int as strict_int;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;

fn no_attribute(ctx: &Ctx<'_>, v: &Value, name: &str) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        ctx.host.type_name(v)
    )))
}

fn not_an_integer(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    match ctx.host.to_str(v) {
        Ok(s) => value_error(format!("{s} is not an integer")),
        Err(e) => e,
    }
}

/// A number, expression or `None`: nothing to iterate.
fn scalar(v: &Value) -> bool {
    matches!(
        v,
        Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::None | Value::Expr(_)
    )
}

/// `repr(s)` of a `str`.
fn repr(ctx: &Ctx<'_>, s: &str) -> Result<String> {
    ctx.host.repr(&text(s))
}

/// The entries of a `dict` argument, None for anything else.
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<(Value, Value)>>> {
    match v {
        Value::Dict(kv) => Ok(Some(kv.clone())),
        Value::Foreign(_) if ctx.string_value(v).is_none() => match ctx.items(v)? {
            Some(Items::Mapping(kv)) => Ok(Some(kv)),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

pub static ORDINAL: Op = Op::function(
    "ordinal",
    "sympy.utilities.misc.ordinal",
    &[pos("num", Ty::Any)],
    Ty::Any,
    ordinal,
);

fn ordinal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = strict_int(ctx, &a.value(0))?;
    let k = (n.abs() % BigInt::from(100)).to_u32().unwrap_or(0);
    let suffix = match (k, k % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    Ok(text(format!("{n}{suffix}")))
}

pub static AS_INT: Op = Op::function(
    "as_int",
    "sympy.utilities.misc.as_int",
    &[pos("n", Ty::Any), opt("strict", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    as_int,
);

fn as_int(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = a.value(0);
    if a.truthy(ctx, 1)? {
        return strict_int(ctx, &n).map(int_val);
    }
    // `int(n)`, a `TypeError` of it reported as SymPy's `ValueError`.
    let result = match &n {
        Value::Int(_) => return Ok(n.clone()),
        Value::Bool(b) => return Ok(Value::int(i64::from(*b))),
        _ => match ctx.host.int(&n) {
            Ok(i) => i,
            Err(e) if ctx.host.is_type_error(&e) => return Err(not_an_integer(ctx, &n)),
            Err(e) => return Err(e),
        },
    };
    // `if n - result`: a nonzero difference is not an integer.
    let exact = match &n {
        Value::Float(x) => *x == x.trunc(),
        Value::Expr(e) => {
            let diff = ctx
                .core
                .add(vec![e.clone(), ctx.core.integer(result.neg())])?;
            !ctx.truthy(&Value::Expr(diff))?
        }
        _ if ctx.string_value(&n).is_some() => {
            return Err(type_error(
                "unsupported operand type(s) for -: 'str' and 'int'",
            ));
        }
        _ => {
            let diff =
                ctx.host
                    .call_method(&n, "__sub__", vec![Value::Int(result.clone())], vec![])?;
            !ctx.truthy(&diff)?
        }
    };
    if !exact {
        return Err(not_an_integer(ctx, &n));
    }
    Ok(Value::Int(result))
}

pub static FUNC_NAME: Op = Op::function(
    "func_name",
    "sympy.utilities.misc.func_name",
    &[pos("x", Ty::Any), opt("short", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    func_name,
);

fn func_name(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = ctx.host.func_name(&a.value(0));
    let name = match name.rsplit_once('.') {
        Some((_, last)) => last.to_string(),
        None => name,
    };
    if !a.truthy(ctx, 1)? {
        return Ok(text(name));
    }
    Ok(text(match name.as_str() {
        "GreaterThan" => "Ge",
        "StrictGreaterThan" => "Gt",
        "LessThan" => "Le",
        "StrictLessThan" => "Lt",
        "Equality" => "Eq",
        "Unequality" => "Ne",
        other => other,
    }))
}

pub static REPLACE: Op = Op::function(
    "misc.replace",
    "sympy.utilities.misc.replace",
    &[pos("string", Ty::Any), varargs("reps", Ty::Any)],
    Ty::Any,
    replace,
);

/// `str.replace(old, new[, count])` of the unpacked `kv`.
fn str_replace(ctx: &Ctx<'_>, string: &Value, kv: &Value) -> Result<Value> {
    let Some(s) = ctx.string_value(string) else {
        return Err(no_attribute(ctx, string, "replace"));
    };
    if scalar(kv) {
        return Err(type_error(format!(
            "str.replace() argument after * must be an iterable, not {}",
            ctx.host.type_name(kv)
        )));
    }
    let items = list(ctx, kv)?;
    if items.len() < 2 {
        return Err(type_error(format!(
            "replace() takes at least 2 positional arguments ({} given)",
            items.len()
        )));
    }
    if items.len() > 3 {
        return Err(type_error(format!(
            "replace() takes at most 3 positional arguments ({} given)",
            items.len()
        )));
    }
    let mut parts = Vec::with_capacity(2);
    for (i, item) in items.iter().take(2).enumerate() {
        match ctx.string_value(item) {
            Some(t) => parts.push(t),
            None => {
                return Err(type_error(format!(
                    "replace() argument {} must be str, not {}",
                    i + 1,
                    ctx.host.type_name(item)
                )));
            }
        }
    }
    let count = match items.get(2) {
        Some(c) => ctx.index(c, "count")?,
        None => -1,
    };
    Ok(text(match usize::try_from(count) {
        Ok(n) => s.replacen(parts[0].as_str(), &parts[1], n),
        Err(_) => s.replace(parts[0].as_str(), &parts[1]),
    }))
}

/// `re.sub` of the alternation of the escaped keys (in their order) by
/// the value of the key matched: at each position the first key that
/// matches wins, and an empty match is not taken twice at one position.
fn replace_all(ctx: &Ctx<'_>, string: &Value, reps: &[(Value, Value)]) -> Result<Value> {
    if reps.is_empty() {
        return Ok(string.clone());
    }
    let mut keys = Vec::with_capacity(reps.len());
    for (k, _) in reps {
        match ctx.string_value(k) {
            Some(t) => keys.push(t),
            None => {
                return Err(type_error(format!(
                    "decoding to str: need a bytes-like object, {} found",
                    ctx.host.type_name(k)
                )));
            }
        }
    }
    let Some(s) = ctx.string_value(string) else {
        return Err(type_error(format!(
            "expected string or bytes-like object, got '{}'",
            ctx.host.type_name(string)
        )));
    };
    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    let mut at = 0;
    let mut must_advance = false;
    while at <= s.len() {
        let rest = &s[at..];
        let hit = keys
            .iter()
            .position(|k| rest.starts_with(k.as_str()) && !(must_advance && k.is_empty()));
        match hit {
            Some(i) => {
                let Some(new) = ctx.string_value(&reps[i].1) else {
                    return Err(type_error(format!(
                        "sequence item 0: expected str instance, {} found",
                        ctx.host.type_name(&reps[i].1)
                    )));
                };
                out.push_str(&s[copied..at]);
                out.push_str(&new);
                at += keys[i].len();
                copied = at;
                must_advance = keys[i].is_empty();
            }
            None => {
                must_advance = false;
                match rest.chars().next() {
                    Some(c) => at += c.len_utf8(),
                    None => break,
                }
            }
        }
    }
    out.push_str(&s[copied..]);
    Ok(text(out))
}

/// `dict(reps)` of `(key, value)` pairs: a repeated key keeps its first
/// place and takes the last value.
fn pairs(ctx: &Ctx<'_>, reps: &[Value]) -> Result<Vec<(Value, Value)>> {
    let mut items = Vec::with_capacity(reps.len());
    for (i, rep) in reps.iter().enumerate() {
        if scalar(rep) {
            return Err(type_error("object is not iterable"));
        }
        let pair = list(ctx, rep)?;
        if pair.len() != 2 {
            return Err(value_error(format!(
                "dictionary update sequence element #{i} has length {}; 2 is required",
                pair.len()
            )));
        }
        items.push((pair[0].clone(), pair[1].clone()));
    }
    let dictionary = ctx.host.dictionary(items)?;
    match ctx.items(&dictionary)? {
        Some(Items::Mapping(kv)) => Ok(kv),
        _ => Err(type_error("expected a dictionary")),
    }
}

fn replace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let string = a.value(0);
    if let [kv] = a.varargs.as_slice() {
        return match mapping(ctx, kv)? {
            Some(reps) => replace_all(ctx, &string, &reps),
            None => str_replace(ctx, &string, kv),
        };
    }
    let reps = pairs(ctx, &a.varargs)?;
    replace_all(ctx, &string, &reps)
}

pub static TRANSLATE: Op = Op::function(
    "translate",
    "sympy.utilities.misc.translate",
    &[
        pos("s", Ty::Any),
        pos("a", Ty::Any),
        opt("b", Ty::Any, Lit::None),
        opt("c", Ty::Any, Lit::None),
    ],
    Ty::Any,
    translate,
);

/// The text of a `str.maketrans` argument.
fn table_text(ctx: &Ctx<'_>, v: &Value, position: usize) -> Result<String> {
    ctx.string_value(v).ok_or_else(|| {
        type_error(format!(
            "maketrans() argument {position} must be str, not {}",
            ctx.host.type_name(v)
        ))
    })
}

fn translate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (mut s, old, new, deleted) = (a.value(0), a.value(1), a.value(2), a.value(3));
    let mut reps: Vec<(Value, Value)> = vec![];
    let (from, to, delete) = if old.is_none() {
        if !deleted.is_none() {
            return Err(value_error(format!(
                "c should be None when a=None is passed, instead got {}",
                ctx.host.to_str(&deleted)?
            )));
        }
        if new.is_none() {
            return Ok(s);
        }
        (String::new(), String::new(), new)
    } else if let Some(entries) = mapping(ctx, &old)? {
        // One-character entries translate; SymPy pops them from the
        // caller's dictionary and replaces by the rest.
        let (mut short_keys, mut short_values) = (String::new(), String::new());
        for (k, v) in entries {
            if len(ctx, &k)? == 1 && len(ctx, &v)? == 1 {
                short_keys.push_str(&table_text(ctx, &k, 1)?);
                short_values.push_str(&table_text(ctx, &v, 2)?);
                if matches!(old, Value::Foreign(_)) {
                    ctx.host.call_method(&old, "pop", vec![k], vec![])?;
                }
            } else {
                reps.push((k, v));
            }
        }
        (short_keys, short_values, new)
    } else {
        if len(ctx, &old)? != len(ctx, &new)? {
            return Err(value_error("oldchars and newchars have different lengths"));
        }
        (
            table_text(ctx, &old, 1)?,
            table_text(ctx, &new, 2)?,
            deleted,
        )
    };
    if ctx.truthy(&delete)? {
        let gone = table_text(ctx, &delete, 3)?;
        let Some(t) = ctx.string_value(&s) else {
            return Err(no_attribute(ctx, &s, "translate"));
        };
        s = text(t.chars().filter(|c| !gone.contains(*c)).collect::<String>());
    }
    s = replace_all(ctx, &s, &reps)?;
    let Some(t) = ctx.string_value(&s) else {
        return Err(no_attribute(ctx, &s, "translate"));
    };
    // `str.maketrans(a, b)`: a repeated character takes its last image.
    let (from, to): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
    Ok(text(
        t.chars()
            .map(|c| from.iter().rposition(|f| *f == c).map_or(c, |i| to[i]))
            .collect::<String>(),
    ))
}

pub static RAWLINES: Op = Op::function(
    "rawlines",
    "sympy.utilities.misc.rawlines",
    &[pos("s", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        match ctx.string_value(&v) {
            Some(s) => rawlines(ctx, &s).map(text),
            None => Err(no_attribute(ctx, &v, "split")),
        }
    },
);

fn rawlines(ctx: &Ctx<'_>, s: &str) -> Result<String> {
    let lines: Vec<&str> = s.split('\n').collect();
    if lines.len() == 1 {
        return repr(ctx, lines[0]);
    }
    let triple = [s.contains("'''"), s.contains("\"\"\"")];
    if lines.iter().any(|li| li.ends_with(' ')) || s.contains('\\') || (triple[0] && triple[1]) {
        let trailing = s.ends_with('\n');
        let last = lines.len() - 1;
        let mut parts = Vec::with_capacity(lines.len());
        for (i, li) in lines.iter().enumerate() {
            parts.push(if i != last || trailing {
                repr(ctx, &format!("{li}\n"))?
            } else {
                repr(ctx, li)?
            });
        }
        return Ok(format!("(\n    {}\n)", parts.join("\n    ")));
    }
    let body = lines.join("\n    ");
    Ok(if triple[0] {
        format!("dedent(\"\"\"\\\n    {body}\"\"\")")
    } else {
        format!("dedent('''\\\n    {body}''')")
    })
}

pub static STRLINES: Op = Op::function(
    "strlines",
    "sympy.utilities.misc.strlines",
    &[
        pos("s", Ty::Any),
        opt("c", Ty::Any, Lit::Int(64)),
        opt("short", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    strlines,
);

/// Where `str.splitlines` breaks a line.
fn line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{0b}'
            | '\u{0c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

fn strlines(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(s) = ctx.string_value(&a.value(0)) else {
        return Err(value_error("expecting string input"));
    };
    if s.contains('\n') {
        return rawlines(ctx, &s).map(text);
    }
    let quote = if repr(ctx, &s)?.starts_with('"') {
        '"'
    } else {
        '\''
    };
    let raw = if s.contains('\\') { "r" } else { "" };
    let width = a.int(ctx, 1)? - if raw.is_empty() { 2 } else { 3 };
    let chars: Vec<char> = s.chars().collect();
    if width <= 0 && !chars.is_empty() {
        // SymPy's slicing loop never ends here.
        return Err(value_error("c is too small to hold any character"));
    }
    let chunks: Vec<String> = chars
        .chunks(usize::try_from(width.max(1)).unwrap_or(usize::MAX))
        .map(|chunk| chunk.iter().collect())
        .collect();
    if a.truthy(ctx, 2)? && chunks.len() == 1 {
        // The second line of `(\n<quoted>\n)` as `str.splitlines` cuts it.
        let line = format!("{raw}{quote}{}{quote}", chunks[0]);
        let end = line.find(line_break).unwrap_or(line.len());
        return Ok(text(&line[..end]));
    }
    let joint = format!("{quote}\n{raw}{quote}");
    Ok(text(format!(
        "(\n{raw}{quote}{}{quote}\n)",
        chunks.join(&joint)
    )))
}

pub static GET_MOD_FUNC: Op = Op::function(
    "get_mod_func",
    "sympy.utilities.source.get_mod_func",
    &[pos("callback", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        let Some(s) = ctx.string_value(&v) else {
            return Err(no_attribute(ctx, &v, "rfind"));
        };
        Ok(match s.rsplit_once('.') {
            Some((module, name)) => Value::Tuple(vec![text(module), text(name)]),
            None => Value::Tuple(vec![v, text("")]),
        })
    },
);

const MATHML_HEADER: &str = "<math xmlns:mml=\"http://www.w3.org/1998/Math/MathML\"\n      \
     xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n      \
     xsi:schemaLocation=\"http://www.w3.org/1998/Math/MathML\n        \
     http://www.w3.org/Math/XMLSchema/mathml2/mathml2.xsd\">";

pub static ADD_MATHML_HEADERS: Op = Op::function(
    "add_mathml_headers",
    "sympy.utilities.mathml.add_mathml_headers",
    &[pos("s", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        match ctx.string_value(&v) {
            Some(s) => Ok(text(format!("{MATHML_HEADER}{s}</math>"))),
            None => Err(type_error(format!(
                "can only concatenate str (not \"{}\") to str",
                ctx.host.type_name(&v)
            ))),
        }
    },
);

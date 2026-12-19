//! `symbols()`: symbols from a string of names with SymPy's syntax
//! (separators, `x:3` and `a:d` ranges, `\,` escapes), or a container of
//! such strings; plain `Symbol`s natively, any other `cls` called through
//! the host.

use bela_core::Error;
use bela_core::assume::Fact;

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Kind, Lit, Op, Param, Ty, pos, varkw};
use crate::value::Value;

pub static SYMBOLS: Op = Op::function(
    "symbols",
    "sympy.core.symbol.symbols",
    &[
        pos("names", Ty::Any),
        Param {
            name: "cls",
            kind: Kind::KeywordOnly,
            ty: Ty::Any,
            default: Some(Lit::Name("Symbol")),
        },
        varkw("args"),
    ],
    Ty::Any,
    symbols,
);

fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

/// Python's `str.isspace` for one character (`str.split()`'s separators).
fn is_py_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

/// One name of `symbols()`, as the pieces of its ranges: each piece is the
/// list of strings it stands for. `None` if a range is empty.
fn expand_ranges(name: &str) -> Result<Option<Vec<Vec<String>>>> {
    let mut split = range_split(name);
    // One layer of parentheses around a range is dropped: `x(:3)`.
    for i in 1..split.len().saturating_sub(1) {
        if split[i].contains(':')
            && split[i] != ":"
            && split[i - 1].ends_with('(')
            && split[i + 1].starts_with(')')
        {
            split[i - 1].pop();
            split[i + 1].remove(0);
        }
    }
    let mut pieces = Vec::with_capacity(split.len());
    for s in split {
        if !s.contains(':') {
            pieces.push(vec![s]);
            continue;
        }
        if s.ends_with(':') {
            return Err(value_error("missing end range"));
        }
        let mut ends = s.split(':');
        let (Some(a), Some(b), None) = (ends.next(), ends.next(), ends.next()) else {
            return Err(value_error("too many values to unpack (expected 2)"));
        };
        let range: Vec<String> = if b.ends_with(|c: char| c.is_ascii_digit()) {
            let lo = if a.is_empty() { 0 } else { int(a)? };
            (lo..int(b)?).map(|i| i.to_string()).collect()
        } else {
            const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
            let index = |s: &str| {
                LETTERS
                    .find(s)
                    .ok_or_else(|| value_error("substring not found"))
            };
            let lo = index(if a.is_empty() { "a" } else { a })?;
            let hi = index(b)?;
            (lo..=hi)
                .filter_map(|i| LETTERS.get(i..=i))
                .map(str::to_string)
                .collect()
        };
        if range.is_empty() {
            return Ok(None);
        }
        pieces.push(range);
    }
    Ok(Some(pieces))
}

fn int(s: &str) -> Result<i64> {
    s.trim()
        .parse()
        .map_err(|_| value_error(format!("invalid literal for int() with base 10: '{s}'")))
}

/// The name split around its ranges (`[0-9]*:[0-9]+` or
/// `[a-zA-Z]?:[a-zA-Z]`), the ranges included: text and ranges alternate,
/// starting and ending with (possibly empty) text.
fn range_split(name: &str) -> Vec<String> {
    let c: Vec<char> = name.chars().collect();
    let n = c.len();
    let range_at = |i: usize| -> Option<usize> {
        let mut j = i;
        while j < n && c[j].is_ascii_digit() {
            j += 1;
        }
        if j < n && c[j] == ':' {
            let mut k = j + 1;
            while k < n && c[k].is_ascii_digit() {
                k += 1;
            }
            if k > j + 1 {
                return Some(k);
            }
        }
        let alpha = |k: usize| k < n && c[k].is_ascii_alphabetic();
        if alpha(i) && i + 1 < n && c[i + 1] == ':' && alpha(i + 2) {
            return Some(i + 3);
        }
        if i < n && c[i] == ':' && alpha(i + 1) {
            return Some(i + 2);
        }
        None
    };
    let mut out = Vec::new();
    let (mut i, mut last) = (0, 0);
    while i < n {
        match range_at(i) {
            Some(e) => {
                out.push(c[last..i].iter().collect());
                out.push(c[i..e].iter().collect());
                i = e;
                last = e;
            }
            None => i += 1,
        }
    }
    out.push(c[last..].iter().collect());
    out
}

/// Every string made of one choice from each piece, the last varying
/// fastest.
fn product(pieces: &[Vec<String>]) -> Vec<String> {
    let mut out = vec![String::new()];
    for piece in pieces {
        out = out
            .iter()
            .flat_map(|pre| piece.iter().map(move |s| format!("{pre}{s}")))
            .collect();
    }
    out
}

/// The names of a `symbols()` string, separated by commas or spaces, with
/// the escaped separators (`\,`, `\:`, `\ `) replaced by characters the
/// string doesn't have (restored in the names afterwards). The flag is
/// whether a trailing comma asks for a tuple.
#[allow(clippy::type_complexity)]
fn split_names(names: &str) -> Result<(Vec<String>, bool, Vec<(char, char)>)> {
    let mut s = names.to_string();
    let mut literals = Vec::new();
    let mut marker = 0u32;
    for (escape, lit) in [("\\,", ','), ("\\:", ':'), ("\\ ", ' ')] {
        if s.contains(escape) {
            let c = loop {
                match char::from_u32(marker) {
                    Some(c) if !s.contains(c) => break c,
                    _ => marker += 1,
                }
            };
            marker += 1;
            s = s.replace(escape, c.encode_utf8(&mut [0; 4]));
            literals.push((c, lit));
        }
    }
    let mut t = s.trim_matches(is_py_space);
    let as_seq = t.ends_with(',');
    if as_seq {
        t = t[..t.len() - 1].trim_end_matches(is_py_space);
    }
    if t.is_empty() {
        return Err(value_error("no symbols given"));
    }
    let mut out = Vec::new();
    for part in t.split(',') {
        let part = part.trim_matches(is_py_space);
        if part.is_empty() {
            return Err(value_error("missing symbol between commas"));
        }
        out.extend(
            part.split(is_py_space)
                .filter(|n| !n.is_empty())
                .map(str::to_string),
        );
    }
    Ok((out, as_seq, literals))
}

/// `name` with the escaped separators restored.
fn restore(literals: &[(char, char)], name: &str) -> String {
    if literals.is_empty() {
        return name.to_string();
    }
    name.chars()
        .map(|c| literals.iter().find(|l| l.0 == c).map_or(c, |l| l.1))
        .collect()
}

/// What makes each symbol: a native `Symbol` with the assumptions read
/// once, or a call of the host class `cls` with the keyword arguments.
enum Maker {
    Plain(Vec<(Fact, bool)>, Vec<(String, bool)>),
    Dummy(Vec<(Fact, bool)>, Vec<(String, bool)>),
    /// `Wild(name, **assumptions)` (no `exclude` or `properties`).
    Wild(Vec<(Fact, bool)>),
    /// `Function(name, **assumptions)`: an undefined function class.
    Function(Vec<(Fact, bool)>),
    Call(Value, Vec<(String, Value)>),
}

impl Maker {
    fn make(&self, ctx: &Ctx<'_>, name: &str) -> Result<Value> {
        match self {
            Maker::Plain(given, custom) => Ok(Value::Expr(ctx.core.symbol_custom(
                Some(name),
                given,
                custom,
                None,
            )?)),
            Maker::Dummy(given, custom) => Ok(Value::Expr(ctx.core.symbol_custom(
                Some(name),
                given,
                custom,
                Some(None),
            )?)),
            Maker::Wild(given) => Ok(Value::Expr(ctx.core.wild(name, given, vec![], vec![])?)),
            Maker::Function(given) => {
                let head = bela_core::function::FunctionHead::undefined(name, given)?;
                Ok(Value::Expr(bela_core::raw::function_class(
                    ctx.core,
                    &bela_core::raw::FunctionRef::Head(head),
                )))
            }
            Maker::Call(Value::None, _) => Err(NativeError::Core(Error::Type(
                "'NoneType' object is not callable".into(),
            ))),
            Maker::Call(cls, kwargs) => {
                ctx.host
                    .call_kw_preserving(cls, vec![Value::str(name)], kwargs.clone())
            }
        }
    }
}

/// The assumptions of `Symbol(name, **kwargs)`: SymPy's facts, and the
/// others (custom ones, kept by name); a None value is not given (an error
/// for commutativity, as `Symbol._sanitize`).
fn assumptions(ctx: &Ctx<'_>, kwargs: &[(String, Value)], class: &str) -> Result<Maker> {
    let (mut given, mut custom) = (vec![], vec![]);
    for (k, v) in kwargs {
        let Some(fact) = Fact::from_name(k) else {
            if !v.is_none() {
                custom.push((k.clone(), ctx.truthy(v)?));
            }
            continue;
        };
        // `fuzzy_bool(commutative)`: None, or a value equal to neither True
        // nor False (`x`, `E`, `5`, ...), is an error.
        if fact == Fact::Commutative
            && (v.is_none()
                || !(ctx.host.eq(v, &Value::Bool(true))? || ctx.host.eq(v, &Value::Bool(false))?))
        {
            return Err(value_error(format!(
                "{class} commutativity must be True or False."
            )));
        }
        if v.is_none() {
            continue;
        }
        given.push((fact, ctx.truthy(v)?));
    }
    Ok(Maker::Plain(given, custom))
}

/// `symbols(names, *, cls=Symbol, **args)`: symbols from a string of names
/// separated by commas or spaces (a tuple, or a single symbol for one
/// name; a trailing comma or `seq=True` always gives a tuple), with ranges
/// `x:3` (`x0, x1, x2`) and `a:d` (`a, b, c, d`); or, for an iterable of
/// such strings, a container of the same type. The keyword arguments are
/// given to every symbol.
fn symbols(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(1);
    let mut seq_arg = None;
    let mut rest = vec![];
    for (k, v) in &a.varkw {
        if k == "seq" {
            seq_arg = Some(v.clone());
        } else {
            rest.push((k.clone(), v.clone()));
        }
    }
    // An explicit `cls=None` is called (and fails) as in SymPy.
    let maker = if ctx.host.is_builtin(&cls, "Symbol")
        || matches!(&cls, Value::Class(n) if &**n == "Symbol")
    {
        assumptions(ctx, &rest, "Symbol")?
    } else if matches!(&cls, Value::Class(n) if &**n == "Dummy") {
        // Natively (a class by name): fresh dummies.
        match assumptions(ctx, &rest, "Dummy")? {
            Maker::Plain(g, c) => Maker::Dummy(g, c),
            m => m,
        }
    } else if let Value::Class(n) = &cls
        && matches!(&**n, "Wild" | "Function")
        && rest.iter().all(|(k, _)| Fact::from_name(k).is_some())
    {
        // Natively (a class by name): wilds and undefined functions with
        // SymPy's assumptions only.
        match (&**n, assumptions(ctx, &rest, n)?) {
            ("Wild", Maker::Plain(g, _)) => Maker::Wild(g),
            (_, Maker::Plain(g, _)) => Maker::Function(g),
            (_, m) => m,
        }
    } else {
        Maker::Call(cls, rest)
    };
    go(ctx, &a.value(0), &maker, seq_arg.as_ref())
}

fn go(ctx: &Ctx<'_>, names: &Value, maker: &Maker, seq_arg: Option<&Value>) -> Result<Value> {
    let Some(text) = ctx.string_value(names) else {
        // An iterable of names: a container of the same type.
        let items = match names {
            Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => xs.clone(),
            v => match ctx.host.items(v)? {
                Some(Items::Sequence(xs) | Items::Set(xs)) => xs,
                Some(Items::Mapping(kv)) => kv.into_iter().map(|(k, _)| k).collect(),
                None => {
                    return Err(NativeError::Core(Error::Type(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(v)
                    ))));
                }
            },
        };
        let out = items
            .iter()
            .map(|n| go(ctx, n, maker, seq_arg))
            .collect::<Result<Vec<_>>>()?;
        return match names {
            Value::List(_) => Ok(Value::List(out)),
            Value::Tuple(_) => Ok(Value::Tuple(out)),
            Value::Set(_) => Ok(Value::Set(out)),
            v => {
                let t = ctx.host.class_of(v)?;
                ctx.host.call(&t, vec![Value::List(out)])
            }
        };
    };
    let (names, as_seq, literals) = split_names(&text)?;
    let mut seq = match seq_arg {
        Some(s) => ctx.truthy(s)?,
        None => as_seq,
    };
    let mut result = Vec::new();
    for name in names {
        if !name.contains(':') {
            result.push(maker.make(ctx, &restore(&literals, &name))?);
            continue;
        }
        let Some(pieces) = expand_ranges(&name)? else {
            continue;
        };
        seq = true;
        for s in product(&pieces) {
            result.push(maker.make(ctx, &restore(&literals, &s))?);
        }
    }
    if !seq && result.len() <= 1 {
        return Ok(result.pop().unwrap_or(Value::Tuple(vec![])));
    }
    Ok(Value::Tuple(result))
}

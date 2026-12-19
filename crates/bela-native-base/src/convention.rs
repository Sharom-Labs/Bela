//! Convention-style string keywords (`bernoulli(n, convention="minus")`,
//! Fourier `convention=`, future ones), alternative keywords of which exactly
//! one is required (`elliptic_k(parameter=m)` or `elliptic_k(modulus=k)`) and
//! `Function.with_options`.
//!
//! The rule (native API design, "Functions sweep"): matching ignores case
//! and accepts each choice's short documented synonym list; there is no
//! fuzzy matching or typo correction; an unknown value raises and lists
//! every accepted spelling; output always shows the canonical spelling.
//! Both adapters reach this through the operation table, so Python and C
//! accept and reject the same spellings.

use bela_core::Error;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kind, Op};
use crate::value::Value;

/// One accepted value of a convention keyword.
#[derive(Debug)]
pub struct Choice {
    /// The spelling shown in output and in `with_options` reprs.
    pub canonical: &'static str,
    /// Other accepted spellings (matched ignoring case, like `canonical`).
    pub synonyms: &'static [&'static str],
    /// What the choice means, for error messages and documentation.
    pub meaning: &'static str,
}

/// A convention keyword parameter of an operation and its choices.
#[derive(Debug)]
pub struct Convention {
    /// The keyword it is passed as (`"convention"`).
    pub keyword: &'static str,
    pub choices: &'static [Choice],
}

impl Choice {
    fn spellings(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.canonical).chain(self.synonyms.iter().copied())
    }
}

impl Convention {
    /// The choice `text` spells, ignoring case only.
    pub fn parse(&self, function: &str, text: &str) -> Result<&'static Choice> {
        let wanted = text.to_lowercase();
        self.choices
            .iter()
            .find(|choice| choice.spellings().any(|s| s.to_lowercase() == wanted))
            .ok_or_else(|| {
                Error::InvalidArgument(format!(
                    "{function}(): unknown {} '{text}'; accepted: {}",
                    self.keyword,
                    self.accepted()
                ))
                .into()
            })
    }

    /// Every accepted spelling with its meaning, canonical spelling first.
    pub fn accepted(&self) -> String {
        self.choices
            .iter()
            .map(|choice| {
                let mut text = format!("'{}'", choice.canonical);
                if !choice.synonyms.is_empty() {
                    let others: Vec<String> =
                        choice.synonyms.iter().map(|s| format!("'{s}'")).collect();
                    text.push_str(&format!(" (or {})", others.join(", ")));
                }
                text.push_str(&format!(" for {}", choice.meaning));
                text
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn read(&self, c: &Ctx<'_>, function: &str, value: &Value) -> Result<&'static Choice> {
        let text = c.string_value(value).ok_or_else(|| {
            Error::Type(format!(
                "{function}(): {} must be a string; accepted: {}",
                self.keyword,
                self.accepted()
            ))
        })?;
        self.parse(function, &text)
    }
}

/// The adapters' short name of an operation (`"native.bernoulli"` is
/// `bernoulli`).
pub fn short_name(op: &Op) -> &'static str {
    op.name.rsplit('.').next().unwrap_or(op.name)
}

/// The choice passed for parameter `index` of `a`, which must be one of
/// its operation's declared conventions.
pub fn choice(c: &Ctx<'_>, a: &Args, index: usize) -> Result<&'static Choice> {
    let op = a.op;
    let name = op.params[index].name;
    let convention = op
        .conventions
        .iter()
        .find(|convention| convention.keyword == name)
        .unwrap_or_else(|| panic!("{}: {name} is not a declared convention", op.name));
    convention.read(c, short_name(op), &a.value(index))
}

/// The one parameter of `indices` given in `a`, by index, as an
/// expression: for convention traps spelled as alternative keywords
/// (`parameter=` or `modulus=`), where exactly one is required. Giving none
/// or several raises a `TypeError` naming them all, followed by the
/// operation's missing-argument hint.
pub fn exactly_one(c: &Ctx<'_>, a: &Args, indices: &[usize]) -> Result<(usize, bela_core::Expr)> {
    let op = a.op;
    let given: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&i| !a.value(i).is_none())
        .collect();
    if let [i] = given[..] {
        return Ok((i, a.expr(c, i)?));
    }
    let quoted = |list: &[usize]| {
        list.iter()
            .map(|&i| format!("'{}'", op.params[i].name))
            .collect::<Vec<_>>()
    };
    let all = quoted(indices).join(" or ");
    let mut message = if given.is_empty() {
        format!("{}() needs exactly one of {all}", short_name(op))
    } else {
        format!(
            "{}() takes exactly one of {all}, got {}",
            short_name(op),
            quoted(&given).join(" and ")
        )
    };
    if let Some(hint) = op.missing_argument_hint {
        message.push_str("; ");
        message.push_str(hint);
    }
    Err(Error::Type(message).into())
}

/// Check the options `Function.with_options(**options)` fixes for `op`.
/// Each must be a keyword-only parameter; convention values must be
/// accepted spellings. Returns each option's canonical spelling when it is
/// a convention (so reprs show the canonical form), otherwise `None`.
pub fn with_options(
    c: &Ctx<'_>,
    op: &Op,
    options: &[(String, Value)],
) -> Result<Vec<Option<&'static str>>> {
    let function = short_name(op);
    let keywords: Vec<&str> = op
        .params
        .iter()
        .filter(|p| p.kind == Kind::KeywordOnly)
        .map(|p| p.name)
        .collect();
    let listing = || {
        if keywords.is_empty() {
            format!("{function} has no keyword options")
        } else {
            format!("{function}'s options are: {}", keywords.join(", "))
        }
    };
    options
        .iter()
        .map(|(name, value)| {
            match op.params.iter().find(|p| p.name == name.as_str()) {
                Some(p) if p.kind == Kind::KeywordOnly => {}
                Some(_) => {
                    return Err(Error::Type(format!(
                        "{function}.with_options(): '{name}' is an argument, not an option; \
                         with_options fixes keyword options ({})",
                        listing()
                    ))
                    .into());
                }
                None => {
                    return Err(Error::Type(format!(
                        "{function}.with_options(): unknown option '{name}'; {}",
                        listing()
                    ))
                    .into());
                }
            }
            Ok(
                match op
                    .conventions
                    .iter()
                    .find(|conv| conv.keyword == name.as_str())
                {
                    Some(convention) => Some(convention.read(c, function, value)?.canonical),
                    None => None,
                },
            )
        })
        .collect()
}

/// The options of `fixed` updated by `given` (`f.with_options(**given)`):
/// a given option replaces the fixed one of that name, others are kept in
/// order, and new ones follow. Checks `given` as [`with_options`] does and
/// stores convention values in their canonical spelling.
pub fn merge_options(
    c: &Ctx<'_>,
    op: &Op,
    fixed: &[(String, Value)],
    given: Vec<(String, Value)>,
) -> Result<Vec<(String, Value)>> {
    let canonical = with_options(c, op, &given)?;
    let mut merged: Vec<(String, Value)> = fixed
        .iter()
        .filter(|(key, _)| !given.iter().any(|(name, _)| name == key))
        .cloned()
        .collect();
    for ((key, value), canonical) in given.into_iter().zip(canonical) {
        merged.push((key, canonical.map_or(value, Value::str)));
    }
    Ok(merged)
}

/// The keywords of a call of a `Function` whose options `fixed` were set by
/// `with_options`, with the call's own `given` keywords. A given keyword
/// that repeats a fixed option with the same value is accepted; a different
/// value raises, since the call would no longer be the same function
/// (native API design, "Functions sweep", decided 2026-12-10).
pub fn call_keywords(
    c: &Ctx<'_>,
    op: &Op,
    fixed: &[(String, Value)],
    given: Vec<(String, Value)>,
) -> Result<Vec<(String, Value)>> {
    let function = short_name(op);
    let mut keywords: Vec<(String, Value)> = fixed.to_vec();
    for (key, value) in given {
        match fixed.iter().find(|(name, _)| *name == key) {
            Some((_, held)) if same_option(c, op, &key, held, &value)? => {}
            Some((_, held)) => {
                return Err(Error::Type(format!(
                    "{key} is fixed to {} by with_options; use {function} directly, \
                     or .with_options({key}=...)",
                    shown(held)
                ))
                .into());
            }
            None => keywords.push((key, value)),
        }
    }
    Ok(keywords)
}

/// Whether two values of option `name` choose the same function.
fn same_option(c: &Ctx<'_>, op: &Op, name: &str, a: &Value, b: &Value) -> Result<bool> {
    if let Some(convention) = op.conventions.iter().find(|conv| conv.keyword == name) {
        let function = short_name(op);
        let (a, b) = (
            convention.read(c, function, a)?,
            convention.read(c, function, b)?,
        );
        return Ok(std::ptr::eq(a, b));
    }
    Ok(match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Bool(_), _) | (_, Value::Bool(_)) => false,
        (Value::None, Value::None) => true,
        (Value::None, _) | (_, Value::None) => false,
        (Value::Str(x), Value::Str(y)) => x == y,
        _ => match (option_expr(c, a), option_expr(c, b)) {
            (Some(x), Some(y)) => {
                let (x, y) = (c.core.import(&x)?, c.core.import(&y)?);
                x == y
            }
            _ => false,
        },
    })
}

fn option_expr(c: &Ctx<'_>, value: &Value) -> Option<bela_core::Expr> {
    match value {
        Value::Int(n) => Some(c.core.integer(n.clone())),
        Value::Float(x) => Some(c.core.float(*x)),
        other => other.to_expr(),
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::Str(text) => format!("'{text}'"),
        other => other.py_str().unwrap_or_else(|_| "its value".into()),
    }
}

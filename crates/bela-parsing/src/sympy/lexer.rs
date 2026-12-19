//! Python's tokens, as far as SymPy-syntax expressions use them.

use super::Fail;
use bela_core::symbol_scripts::{ScriptedName, decode, is_script};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    /// A name (`x`, `sin`, `alpha1`).
    Name(String),
    Scripted(Box<ScriptedName>),
    /// A number literal as written (`12`, `1.5e-3`, `0x1f`, `2j`).
    Number(String),
    /// An operator or delimiter (`**`, `(`, `,`, `!`).
    Op(&'static str),
    /// A plain string literal (`'-'`), without escapes or prefixes.
    Str(String),
}

/// The operators, longest first.
const OPS: &[&str] = &[
    "**", "//", "<=", ">=", "==", "!=", ">>", "<<", "+", "-", "*", "/", "%", "^", "(", ")", "[",
    "]", "{", "}", ",", "<", ">", "!", "=", "&", "|", "~", ".", ":", "@", ";",
];

pub(super) fn operator(text: &str) -> Option<&'static str> {
    OPS.iter().copied().find(|op| *op == text)
}

fn is_name_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_name_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// The end of the number literal starting at `i` (Python's `Number`
/// token: decimal, hex, octal and binary integers, floats with exponents
/// and an imaginary `j`).
fn number_end(s: &[char], mut i: usize) -> usize {
    let n = s.len();
    if s[i] == '0' && i + 1 < n && matches!(s[i + 1], 'x' | 'X' | 'o' | 'O' | 'b' | 'B') {
        i += 2;
        while i < n && (s[i].is_ascii_hexdigit() || s[i] == '_') {
            i += 1;
        }
        return i;
    }
    while i < n && (s[i].is_ascii_digit() || s[i] == '_') {
        i += 1;
    }
    if i < n && s[i] == '.' {
        i += 1;
        while i < n && (s[i].is_ascii_digit() || s[i] == '_') {
            i += 1;
        }
    }
    if i < n && matches!(s[i], 'e' | 'E') {
        let mut j = i + 1;
        if j < n && matches!(s[j], '+' | '-') {
            j += 1;
        }
        if j < n && s[j].is_ascii_digit() {
            i = j;
            while i < n && (s[i].is_ascii_digit() || s[i] == '_') {
                i += 1;
            }
        }
    }
    if i < n && matches!(s[i], 'j' | 'J') {
        i += 1;
    }
    i
}

fn take_script(input: &[char], i: &mut usize, superscript: bool) -> Option<String> {
    let mut value = String::new();
    while let Some(ch) = input.get(*i).and_then(|&ch| decode(ch, superscript)) {
        value.push(ch);
        *i += 1;
    }
    (!value.is_empty()).then_some(value)
}

// The constructor printer uses this subset of Python's quoted strings.
// Do not extend the compatibility lexer or evaluate arbitrary Python.
fn native_string(input: &[char], i: &mut usize, quote: char) -> Result<String, Fail> {
    let invalid = || Fail::Syntax("invalid native string literal".into());
    let mut text = String::new();
    while let Some(&ch) = input.get(*i) {
        *i += 1;
        match ch {
            ch if ch == quote => return Ok(text),
            '\\' => {
                let escape = *input.get(*i).ok_or_else(invalid)?;
                *i += 1;
                text.push(match escape {
                    '\\' | '\'' | '"' => escape,
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'x' | 'u' | 'U' => {
                        let n = match escape {
                            'x' => 2,
                            'u' => 4,
                            _ => 8,
                        };
                        let digits = input.get(*i..*i + n).ok_or_else(invalid)?;
                        *i += n;
                        let code = digits
                            .iter()
                            .try_fold(0u32, |acc, ch| {
                                ch.to_digit(16).map(|digit| acc * 16 + digit)
                            })
                            .ok_or_else(invalid)?;
                        char::from_u32(code).ok_or_else(invalid)?
                    }
                    _ => return Err(invalid()),
                });
            }
            _ => text.push(ch),
        }
    }
    Err(invalid())
}

/// The tokens of `src`. Comments and anything Python would not tokenize
/// as an expression are rejected (plain string literals are tokens, which
/// only the constructors taking a text argument accept).
pub(crate) fn tokenize(src: &str) -> Result<Vec<Tok>, Fail> {
    tokenize_for(src, false, false)
}

pub(crate) fn tokenize_native(src: &str, scripted: bool) -> Result<Vec<Tok>, Fail> {
    tokenize_for(src, true, scripted)
}

fn tokenize_for(src: &str, native: bool, scripted: bool) -> Result<Vec<Tok>, Fail> {
    let s: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == ' ' || c == '\t' || c == '\x0c' || (native && matches!(c, '\r' | '\n')) {
            i += 1;
            continue;
        }
        if native && matches!(c, '−' | '·' | '⋅') {
            out.push(Tok::Op(if c == '−' { "-" } else { "*" }));
            i += 1;
            continue;
        }
        if native && c == '∞' {
            out.push(Tok::Name("infinity".into()));
            i += 1;
            continue;
        }
        if native && c == '√' {
            out.push(Tok::Op("√"));
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < s.len() && s[i + 1].is_ascii_digit()) {
            let j = number_end(&s, i);
            if native {
                let suffix = if matches!(s[j - 1], 'j' | 'J') {
                    Some(j - 1)
                } else if s.get(j).is_some_and(|c| matches!(c, 'i' | 'I' | 'j' | 'J'))
                    && !s.get(j + 1).is_some_and(|&c| is_name_char(c))
                {
                    Some(j)
                } else {
                    None
                };
                if let Some(end) = suffix {
                    let number: String = s[i..end].iter().collect();
                    return Err(Fail::Syntax(format!(
                        "write {number}*I for an imaginary number; native text has no implicit multiplication"
                    )));
                }
            }
            out.push(Tok::Number(s[i..j].iter().collect()));
            i = j;
            continue;
        }
        if is_name_start(c) || (scripted && is_script(c)) {
            let mut j = i;
            let left_super = scripted.then(|| take_script(&s, &mut j, true)).flatten();
            let left_sub = scripted.then(|| take_script(&s, &mut j, false)).flatten();
            let start = j;
            if !s
                .get(j)
                .is_some_and(|&ch| is_name_start(ch) && (!scripted || !is_script(ch)))
            {
                return Err(Fail::Syntax(
                    "expected a symbol name after its left scripts".into(),
                ));
            }
            j += 1;
            while j < s.len() && is_name_char(s[j]) && (!scripted || !is_script(s[j])) {
                j += 1;
            }
            let base = s[start..j].iter().collect();
            let right_super = scripted.then(|| take_script(&s, &mut j, true)).flatten();
            let right_sub = scripted.then(|| take_script(&s, &mut j, false)).flatten();
            let scripts = [left_super, left_sub, right_super, right_sub];
            out.push(if scripts.iter().any(Option::is_some) {
                Tok::Scripted(Box::new(ScriptedName { base, scripts }))
            } else {
                Tok::Name(base)
            });
            i = j;
            continue;
        }
        if c == '\'' || c == '"' {
            if native {
                i += 1;
                out.push(Tok::Str(native_string(&s, &mut i, c)?));
                continue;
            }
            let Some(len) = s[i + 1..].iter().position(|&d| d == c) else {
                return Err(Fail::Syntax("unterminated string literal".into()));
            };
            let body: String = s[i + 1..i + 1 + len].iter().collect();
            if body.contains('\\') {
                return Err(Fail::Unsupported("a string literal with escapes".into()));
            }
            out.push(Tok::Str(body));
            i += len + 2;
            continue;
        }
        let rest: String = s[i..(i + 2).min(s.len())].iter().collect();
        match OPS.iter().find(|op| rest.starts_with(**op)) {
            Some(op) => {
                out.push(Tok::Op(op));
                i += op.len();
            }
            None => return Err(Fail::Unsupported(format!("character {c:?}"))),
        }
    }
    Ok(out)
}

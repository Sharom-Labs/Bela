//! Morse code.

use super::{delete, is_space, key_error, split_words, string};
use crate::bind::Args;
use crate::context::readers::{assertion, text, type_error, value_error};
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// SymPy's `morse_char`, in its order (`char_morse` is its inverse).
const MORSE_CHAR: &[(&str, &str)] = &[
    (".-", "A"),
    ("-...", "B"),
    ("-.-.", "C"),
    ("-..", "D"),
    (".", "E"),
    ("..-.", "F"),
    ("--.", "G"),
    ("....", "H"),
    ("..", "I"),
    (".---", "J"),
    ("-.-", "K"),
    (".-..", "L"),
    ("--", "M"),
    ("-.", "N"),
    ("---", "O"),
    (".--.", "P"),
    ("--.-", "Q"),
    (".-.", "R"),
    ("...", "S"),
    ("-", "T"),
    ("..-", "U"),
    ("...-", "V"),
    (".--", "W"),
    ("-..-", "X"),
    ("-.--", "Y"),
    ("--..", "Z"),
    ("-----", "0"),
    (".----", "1"),
    ("..---", "2"),
    ("...--", "3"),
    ("....-", "4"),
    (".....", "5"),
    ("-....", "6"),
    ("--...", "7"),
    ("---..", "8"),
    ("----.", "9"),
    (".-.-.-", "."),
    ("--..--", ","),
    ("---...", ":"),
    ("-.-.-.", ";"),
    ("..--..", "?"),
    ("-....-", "-"),
    ("..--.-", "_"),
    ("-.--.", "("),
    ("-.--.-", ")"),
    (".----.", "'"),
    ("-...-", "="),
    (".-.-.", "+"),
    ("-..-.", "/"),
    (".--.-.", "@"),
    ("...-..-", "$"),
    ("-.-.--", "!"),
];

/// The `mapping` argument as text pairs, or None for a false one (the
/// default table).
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<(String, String)>>> {
    if !ctx.truthy(v)? {
        return Ok(None);
    }
    match ctx.items(v)? {
        Some(Items::Mapping(kv)) => kv
            .iter()
            .map(|(k, v)| Ok((string(ctx, k)?, string(ctx, v)?)))
            .collect::<Result<Vec<_>>>()
            .map(Some),
        _ => Err(type_error(format!(
            "'{}' object is not a mapping",
            ctx.host.type_name(v)
        ))),
    }
}

fn lookup<'a>(pairs: &'a [(String, String)], k: &str) -> Result<&'a str> {
    pairs
        .iter()
        .rev()
        .find(|(key, _)| key == k)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| key_error(k))
}

fn encode_morse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let msg = string(ctx, &a.value(0))?;
    let sep = string(ctx, &a.value(1))?;
    let given = a.value(2);
    let mut pairs = match mapping(ctx, &given)? {
        Some(p) => p,
        None => MORSE_CHAR
            .iter()
            .map(|(code, c)| (c.to_string(), code.to_string()))
            .collect(),
    };
    if pairs.iter().any(|(k, _)| *k == sep) {
        return Err(assertion());
    }
    let word_sep = sep.repeat(2);
    // As SymPy, the word separator is stored in the mapping given.
    if matches!(given, Value::Foreign(_)) && ctx.truthy(&given)? {
        ctx.host.call_method(
            &given,
            "__setitem__",
            vec![Value::str(" "), Value::str(&word_sep)],
            vec![],
        )?;
    }
    pairs.push((" ".into(), word_sep.clone()));
    let suffix = msg
        .chars()
        .last()
        .is_some_and(|c| " \t\n\r\x0b\x0c".contains(c));
    let joined = split_words(&msg).join(if word_sep.is_empty() { "" } else { " " });
    let chars: Vec<char> = joined.chars().collect();
    let unknown: Vec<char> = chars
        .iter()
        .copied()
        .filter(|c| !is_space(*c) && !pairs.iter().any(|(k, _)| k.chars().eq([*c])))
        .collect();
    let kept: String = delete(&chars, &unknown).into_iter().collect();
    let mut words = Vec::new();
    for word in split_words(&kept) {
        let codes = word
            .chars()
            .map(|c| lookup(&pairs, &c.to_string()))
            .collect::<Result<Vec<_>>>()?;
        words.push(codes.join(&sep));
    }
    let mut out = words.join(&word_sep);
    if suffix {
        out.push_str(&word_sep);
    }
    Ok(text(out))
}

pub static ENCODE_MORSE: Op = Op::function(
    "encode_morse",
    "sympy.crypto.crypto.encode_morse",
    &[
        pos("msg", Ty::Any),
        opt("sep", Ty::Any, Lit::Str("|")),
        opt("mapping", Ty::Any, Lit::None),
    ],
    Ty::Any,
    encode_morse,
);

fn decode_morse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let msg = string(ctx, &a.value(0))?;
    let sep = string(ctx, &a.value(1))?;
    let pairs = match mapping(ctx, &a.value(2))? {
        Some(p) => p,
        None => MORSE_CHAR
            .iter()
            .map(|(code, c)| (code.to_string(), c.to_string()))
            .collect(),
    };
    let word_sep = sep.repeat(2);
    if word_sep.is_empty() {
        return Err(value_error("empty separator"));
    }
    let strip: Vec<char> = word_sep.chars().collect();
    let stripped = msg.trim_matches(|c| strip.contains(&c));
    let mut words = Vec::new();
    for word in stripped.split(word_sep.as_str()) {
        let mut out = String::new();
        for code in word.split(sep.as_str()) {
            out.push_str(lookup(&pairs, code)?);
        }
        words.push(out);
    }
    Ok(text(words.join(" ")))
}

pub static DECODE_MORSE: Op = Op::function(
    "decode_morse",
    "sympy.crypto.crypto.decode_morse",
    &[
        pos("msg", Ty::Any),
        opt("sep", Ty::Any, Lit::Str("|")),
        opt("mapping", Ty::Any, Lit::None),
    ],
    Ty::Any,
    decode_morse,
);

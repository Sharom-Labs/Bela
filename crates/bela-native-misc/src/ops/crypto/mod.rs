//! `sympy.crypto.crypto`: the classical ciphers, Morse code, the bifid and
//! Hill ciphers, linear feedback shift registers and the toy public-key
//! schemes. Alphabet handling, message preparation and error messages are
//! all here; the block kernels are `bela_ntheory`'s.

use std::collections::{HashMap, HashSet};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::bind::Args;
use crate::context::readers::{integer, list, text, type_error, value_error, zero_division};
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub mod classical;
pub mod lfsr;
pub mod morse;
pub mod polygraphic;
pub mod public_key;
pub mod rsa;

pub const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const BIFID5: &str = "ABCDEFGHIKLMNOPQRSTUVWXYZ";
pub const BIFID6: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
/// Python's `string.printable`.
pub const BIFID10: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ \t\n\r\x0b\x0c";

/// Whether `str.isspace()` holds for the character (`str.split()`'s
/// separators).
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// `s.split()`.
pub fn split_words(s: &str) -> Vec<String> {
    s.split(is_space)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// `"".join(v)`: the text of a `str`, or of an iterable of `str`s.
pub fn joined(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    if let Some(s) = ctx.string_value(v) {
        return Ok(s);
    }
    let mut out = String::new();
    for (i, item) in list(ctx, v)?.iter().enumerate() {
        match ctx.string_value(item) {
            Some(s) => out.push_str(&s),
            None => {
                return Err(type_error(format!(
                    "sequence item {i}: expected str instance, {} found",
                    ctx.host.type_name(item)
                )));
            }
        }
    }
    Ok(out)
}

/// The text of a `str` argument.
pub fn string(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    ctx.string_value(v)
        .ok_or_else(|| type_error(format!("expected a str, got {}", ctx.host.type_name(v))))
}

/// The distinct characters of `s`, in first-seen order (`uniq`).
pub fn uniq(s: &[char]) -> Vec<char> {
    let mut seen = HashSet::new();
    s.iter().copied().filter(|c| seen.insert(*c)).collect()
}

fn sorted_text(chars: impl IntoIterator<Item = char>) -> String {
    let mut v: Vec<char> = chars.into_iter().collect();
    v.sort_unstable();
    v.dedup();
    v.into_iter().collect()
}

/// `s` without the characters of `drop`.
pub fn delete(s: &[char], drop: &[char]) -> Vec<char> {
    let d: HashSet<char> = drop.iter().copied().collect();
    s.iter().copied().filter(|c| !d.contains(c)).collect()
}

/// `s.translate(str.maketrans(a, b))` (equal lengths).
pub fn map_chars(s: &[char], a: &[char], b: &[char]) -> String {
    let m: HashMap<char, char> = a.iter().copied().zip(b.iter().copied()).collect();
    s.iter().map(|c| *m.get(c).unwrap_or(c)).collect()
}

/// `check_and_join(phrase, symbols, filter)` on texts.
pub fn check_join(phrase: &str, symbols: Option<&str>, filter: bool) -> Result<Vec<char>> {
    let rv: Vec<char> = phrase.chars().collect();
    let Some(symbols) = symbols else {
        return Ok(rv);
    };
    let syms: HashSet<char> = symbols.chars().collect();
    let missing = sorted_text(rv.iter().copied().filter(|c| !syms.contains(c)));
    if missing.is_empty() {
        return Ok(rv);
    }
    if !filter {
        return Err(value_error(format!(
            "characters in phrase but not symbols: \"{missing}\""
        )));
    }
    Ok(rv.into_iter().filter(|c| syms.contains(c)).collect())
}

/// `AZ(s)` of one text: its uppercased letters `A-Z`.
pub fn az_text(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .filter(char::is_ascii_uppercase)
        .collect()
}

/// `"".join(AZ(v))`: the whole alphabet for a false value (SymPy's `AZ`
/// reads "no text" as "the alphabet").
fn az_joined(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    if !ctx.truthy(v)? {
        return Ok(UPPERCASE.into());
    }
    if let Some(s) = ctx.string_value(v) {
        return Ok(az_text(&s));
    }
    let mut out = String::new();
    for item in list(ctx, v)? {
        out.push_str(&az_text(&upper_item(ctx, &item)?));
    }
    Ok(out)
}

fn upper_item(ctx: &Ctx<'_>, item: &Value) -> Result<String> {
    ctx.string_value(item).ok_or_else(|| {
        crate::error::NativeError::Core(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'upper'",
            ctx.host.type_name(item)
        )))
    })
}

/// A prepared message, key and alphabet (`_prep`).
pub struct Prep {
    pub msg: Vec<char>,
    pub key: Vec<char>,
    pub alp: Vec<char>,
}

/// SymPy's `_prep(msg, key, alp, default)`: the message and key reduced to
/// the characters of the alphabet (by default their uppercased letters).
pub fn prep(
    ctx: &Ctx<'_>,
    msg: &Value,
    key: &Value,
    alp: &Value,
    default: Option<&str>,
) -> Result<Prep> {
    let (msg, key, alp) = if !ctx.truthy(alp)? {
        match default {
            None => (
                az_joined(ctx, msg)?,
                az_joined(ctx, key)?,
                UPPERCASE.to_string(),
            ),
            Some(d) => (joined(ctx, msg)?, joined(ctx, key)?, d.to_string()),
        }
    } else {
        (joined(ctx, msg)?, joined(ctx, key)?, joined(ctx, alp)?)
    };
    Ok(Prep {
        key: check_join(&key, Some(&alp), true)?,
        msg: check_join(&msg, Some(&alp), true)?,
        alp: alp.chars().collect(),
    })
}

/// Each character's index in the alphabet (the last one, for repeats).
pub fn indices(alp: &[char]) -> HashMap<char, usize> {
    alp.iter()
        .copied()
        .enumerate()
        .map(|(i, c)| (c, i))
        .collect()
}

/// SymPy's `padded_key` on texts.
pub fn padded(key: &[char], symbols: &[char]) -> Result<String> {
    let syms = uniq(symbols);
    if syms.len() != symbols.len() {
        let extra = sorted_text(
            symbols
                .iter()
                .copied()
                .filter(|c| symbols.iter().filter(|d| *d == c).count() > 1),
        );
        return Err(value_error(format!(
            "duplicate characters in symbols: {extra}"
        )));
    }
    let known: HashSet<char> = syms.iter().copied().collect();
    let extra = sorted_text(key.iter().copied().filter(|c| !known.contains(c)));
    if !extra.is_empty() {
        return Err(value_error(format!(
            "characters in key but not symbols: {extra}"
        )));
    }
    let key0 = uniq(key);
    let rest = delete(&syms, &key0);
    Ok(key0.into_iter().chain(rest).collect())
}

/// `sympy.utilities.misc.replace(s, reps)` for a dict: each leftmost match
/// of any key (the first key matching at a position wins, as the regular
/// expression alternation does) is replaced by its value.
fn replace_all(s: &str, reps: &[(String, String)]) -> String {
    if reps.is_empty() {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    'scan: while !rest.is_empty() {
        for (k, v) in reps {
            if !k.is_empty() && rest.starts_with(k.as_str()) {
                out.push_str(v);
                rest = &rest[k.len()..];
                continue 'scan;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// SymPy's `translate(s, a, b, c)`: characters of `a` replaced by those of
/// `b`, characters of `c` deleted; a dict `a` maps characters and
/// substrings and `b` lists the deletions.
pub fn translate(ctx: &Ctx<'_>, s: &str, a: &Value, b: &Value, c: &Value) -> Result<String> {
    let chars: Vec<char> = s.chars().collect();
    if matches!(a, Value::None) {
        if !matches!(c, Value::None) {
            return Err(value_error(format!(
                "c should be None when a=None is passed, instead got {}",
                ctx.host.to_str(c)?
            )));
        }
        if matches!(b, Value::None) {
            return Ok(s.to_string());
        }
        let drop: Vec<char> = string(ctx, b)?.chars().collect();
        return Ok(delete(&chars, &drop).into_iter().collect());
    }
    if ctx.string_value(a).is_none()
        && let Some(Items::Mapping(kv)) = ctx.items(a)?
    {
        let (mut from, mut to, mut long) = (Vec::new(), Vec::new(), Vec::new());
        for (k, v) in &kv {
            let (k, v) = (string(ctx, k)?, string(ctx, v)?);
            if k.chars().count() == 1 && v.chars().count() == 1 {
                from.extend(k.chars());
                to.extend(v.chars());
            } else {
                long.push((k, v));
            }
        }
        let kept = if ctx.truthy(b)? {
            let drop: Vec<char> = string(ctx, b)?.chars().collect();
            delete(&chars, &drop)
        } else {
            chars
        };
        let replaced: Vec<char> = replace_all(&kept.iter().collect::<String>(), &long)
            .chars()
            .collect();
        return Ok(map_chars(&replaced, &from, &to));
    }
    let from: Vec<char> = joined(ctx, a)?.chars().collect();
    if matches!(b, Value::None) {
        return Err(type_error("object of type 'NoneType' has no len()"));
    }
    let to: Vec<char> = joined(ctx, b)?.chars().collect();
    if from.len() != to.len() {
        return Err(value_error("oldchars and newchars have different lengths"));
    }
    let kept = if ctx.truthy(c)? {
        let drop: Vec<char> = string(ctx, c)?.chars().collect();
        delete(&chars, &drop)
    } else {
        chars
    };
    Ok(map_chars(&kept, &from, &to))
}

/// The side of the square an alphabet of `len` symbols fills.
pub fn square_side(len: usize) -> Result<usize> {
    let n = (len as f64).sqrt() as usize;
    match [n.saturating_sub(1), n, n + 1]
        .into_iter()
        .find(|m| m * m == len)
    {
        Some(m) => Ok(m),
        None => Err(value_error(format!(
            "Length of alphabet ({len}) is not a square number."
        ))),
    }
}

/// Python's three-argument `pow(base, exp, m)` on integers.
pub fn pow_mod(base: &BigInt, exp: &BigInt, m: &BigInt) -> Result<BigInt> {
    if m.is_zero() {
        return Err(value_error("pow() 3rd argument cannot be 0"));
    }
    if m.is_positive() {
        return bela_ntheory::util::pow_mod(base, exp, m)
            .ok_or_else(|| value_error("base is not invertible for the given modulus"));
    }
    let r = bela_ntheory::util::pow_mod(base, exp, &-m)
        .ok_or_else(|| value_error("base is not invertible for the given modulus"))?;
    Ok(if r.is_zero() { r } else { r + m })
}

/// Python's `a % n` on integers.
pub fn py_mod(a: &BigInt, n: &BigInt) -> Result<BigInt> {
    if n.is_zero() {
        return Err(zero_division(bela_core::cpython::zero_division_message(
            "integer modulo by zero",
        )));
    }
    Ok(a.mod_floor(n))
}

/// A machine-size count from an integer value.
pub fn count(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    integer(ctx, v)?
        .to_i64()
        .ok_or_else(|| value_error("integer out of range"))
}

fn az(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    if !ctx.truthy(&s)? {
        return Ok(text(UPPERCASE));
    }
    if let Some(t) = ctx.string_value(&s) {
        return Ok(text(az_text(&t)));
    }
    let mut out = Vec::new();
    for item in list(ctx, &s)? {
        out.push(text(az_text(&upper_item(ctx, &item)?)));
    }
    Ok(Value::List(out))
}

pub static AZ: Op = Op::function(
    "AZ",
    "sympy.crypto.crypto.AZ",
    &[opt("s", Ty::Any, Lit::None)],
    Ty::Any,
    az,
);

fn padded_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.value(1).is_none() {
        return Err(bela_core::Error::UnboundLocal(
            "cannot access local variable 's' where it is not associated with a value".into(),
        )
        .into());
    }
    let key: Vec<char> = joined(ctx, &a.value(0))?.chars().collect();
    let symbols: Vec<char> = joined(ctx, &a.value(1))?.chars().collect();
    Ok(text(padded(&key, &symbols)?))
}

pub static PADDED_KEY: Op = Op::function(
    "padded_key",
    "sympy.crypto.crypto.padded_key",
    &[pos("key", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    padded_key,
);

fn check_and_join(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let phrase = joined(ctx, &a.value(0))?;
    let symbols = match a.value(1) {
        Value::None => None,
        s => Some(joined(ctx, &s)?),
    };
    let filter = ctx.truthy(&a.value(2))?;
    let rv = check_join(&phrase, symbols.as_deref(), filter)?;
    Ok(text(rv.into_iter().collect::<String>()))
}

pub static CHECK_AND_JOIN: Op = Op::function(
    "check_and_join",
    "sympy.crypto.crypto.check_and_join",
    &[
        pos("phrase", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("filter", Ty::Any, Lit::None),
    ],
    Ty::Any,
    check_and_join,
);

fn cycle_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = integer(ctx, &a.value(0))?;
    let n = integer(ctx, &a.value(1))?;
    let k = py_mod(&k, &n)?
        .to_i64()
        .ok_or_else(|| value_error("integer out of range"))?;
    let n = n
        .to_i64()
        .ok_or_else(|| value_error("integer out of range"))?;
    Ok(Value::List((k..n).chain(0..k).map(Value::int).collect()))
}

pub static CYCLE_LIST: Op = Op::function(
    "cycle_list",
    "sympy.crypto.crypto.cycle_list",
    &[pos("k", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    cycle_list,
);

/// `KeyError(k)` of a text key.
pub fn key_error(k: &str) -> crate::error::NativeError {
    crate::error::NativeError::Key {
        key: Value::str(k),
        message: format!("'{k}'"),
    }
}

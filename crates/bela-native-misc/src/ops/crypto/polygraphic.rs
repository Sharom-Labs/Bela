//! Ciphers on blocks of symbols: Hill (a matrix acting on blocks) and the
//! bifid ciphers (a Polybius square, with rows and columns mixed).
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use std::collections::HashMap;
use std::sync::Arc;

use num_bigint::BigInt;
use bela_core::Number;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;

use super::{BIFID5, BIFID6, BIFID10, indices, joined, key_error, padded, prep, square_side, uniq};
use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{
    assertion, index_error, text, type_error, value_error, zero_division,
};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{MatrixClass, Value};

fn empty() -> Value {
    Value::str("")
}

/// The key matrix: its size and integer entries, row by row.
fn key_matrix(ctx: &Ctx<'_>, v: &Value) -> Result<(usize, Vec<BigInt>)> {
    let m = ctx.host.matrix(v)?;
    if m.rows != m.cols {
        return Err(assertion());
    }
    let mut entries = Vec::with_capacity(m.rows * m.cols);
    for i in 0..m.rows {
        for j in 0..m.cols {
            match m.get(i, j).as_number() {
                Some(Number::Integer(n)) => entries.push(n.to_big()),
                _ => return Err(type_error("Cannot convert symbols to int")),
            }
        }
    }
    Ok((m.cols, entries))
}

fn hill_text(entries: &[BigInt], k: usize, idx: &[usize], alp: &[char]) -> Value {
    text(
        bela_ntheory::hill(entries, k, idx, alp.len())
            .into_iter()
            .map(|c| alp[c])
            .collect::<String>(),
    )
}

fn block_rest(len: usize, k: usize) -> Result<usize> {
    if k == 0 {
        return Err(zero_division(bela_core::cpython::zero_division_message(
            "integer modulo by zero",
        )));
    }
    Ok(len % k)
}

fn encipher_hill(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (k, entries) = key_matrix(ctx, &a.value(1))?;
    let pad = a.value(3);
    if joined(ctx, &pad)?.chars().count() != 1 {
        return Err(assertion());
    }
    let p = prep(ctx, &a.value(0), &pad, &a.value(2), None)?;
    let index = indices(&p.alp);
    let mut idx: Vec<usize> = p.msg.iter().map(|c| index[c]).collect();
    let r = block_rest(idx.len(), k)?;
    if r != 0 {
        let pad: String = p.key.iter().collect();
        let fill = *index
            .get(&p.key.first().copied().unwrap_or('\0'))
            .filter(|_| p.key.len() == 1)
            .ok_or_else(|| key_error(&pad))?;
        idx.extend(std::iter::repeat_n(fill, k - r));
    }
    Ok(hill_text(&entries, k, &idx, &p.alp))
}

pub static ENCIPHER_HILL: Op = Op::function(
    "encipher_hill",
    "sympy.crypto.crypto.encipher_hill",
    &[
        pos("msg", Ty::Any),
        pos("key", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("pad", Ty::Any, Lit::Str("Q")),
    ],
    Ty::Any,
    encipher_hill,
);

fn decipher_hill(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (k, entries) = key_matrix(ctx, &a.value(1))?;
    let p = prep(ctx, &a.value(0), &empty(), &a.value(2), None)?;
    let index = indices(&p.alp);
    let mut idx: Vec<usize> = p.msg.iter().map(|c| index[c]).collect();
    let r = block_rest(idx.len(), k)?;
    if r != 0 {
        idx.extend(std::iter::repeat_n(0, k - r));
    }
    let n = p.alp.len();
    if n == 1 && k != 0 {
        return Err(index_error("list index out of range"));
    }
    let inverse =
        bela_ntheory::matrix_inv_mod(&entries, k, &BigInt::from(n)).ok_or_else(|| {
            crate::error::transport(MatrixError::NonInvertible(format!(
                "Matrix is not invertible (mod {n})"
            )))
        })?;
    Ok(hill_text(&inverse, k, &idx, &p.alp))
}

pub static DECIPHER_HILL: Op = Op::function(
    "decipher_hill",
    "sympy.crypto.crypto.decipher_hill",
    &[
        pos("msg", Ty::Any),
        pos("key", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
    ],
    Ty::Any,
    decipher_hill,
);

/// Each symbol's (row, column) in the Polybius square of the key padded
/// with the rest of the alphabet.
fn positions(key: &[char], alp: &[char]) -> Result<Vec<(char, (usize, usize))>> {
    let mut long_key = uniq(key);
    if long_key.is_empty() {
        long_key = alp.to_vec();
    }
    let n = square_side(alp.len())?;
    if long_key.len() < n * n {
        let rest: Vec<char> = alp
            .iter()
            .copied()
            .filter(|c| !long_key.contains(c))
            .collect();
        long_key.extend(rest);
    }
    Ok(long_key
        .into_iter()
        .enumerate()
        .map(|(i, ch)| (ch, (i / n, i % n)))
        .collect())
}

fn bifid(msg: &[char], row_col: &[(char, (usize, usize))], decipher: bool) -> Result<Value> {
    let by_char: HashMap<char, (usize, usize)> = row_col.iter().copied().collect();
    let by_pos: HashMap<(usize, usize), char> = row_col.iter().map(|(c, p)| (*p, *c)).collect();
    let pos = msg
        .iter()
        .map(|c| {
            by_char
                .get(c)
                .copied()
                .ok_or_else(|| key_error(&c.to_string()))
        })
        .collect::<Result<Vec<_>>>()?;
    if pos.is_empty() && !decipher {
        return Err(value_error(
            "not enough values to unpack (expected 2, got 0)",
        ));
    }
    let out = if decipher {
        bela_ntheory::bifid_decipher(&pos)
    } else {
        bela_ntheory::bifid_encipher(&pos)
    };
    out.into_iter()
        .map(|p| {
            by_pos.get(&p).copied().ok_or_else(|| NativeError::Key {
                key: Value::Tuple(vec![Value::int(p.0 as i64), Value::int(p.1 as i64)]),
                message: format!("({}, {})", p.0, p.1),
            })
        })
        .collect::<Result<String>>()
        .map(text)
}

fn encipher_bifid(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = prep(ctx, &a.value(0), &a.value(1), &a.value(2), Some(BIFID10))?;
    bifid(&p.msg, &positions(&p.key, &p.alp)?, false)
}

fn decipher_bifid(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = prep(ctx, &a.value(0), &empty(), &a.value(2), Some(BIFID10))?;
    let key: Vec<char> = joined(ctx, &a.value(1))?.chars().collect();
    bifid(&p.msg, &positions(&key, &p.alp)?, true)
}

const MSG_KEY_SYMBOLS: &[crate::op::Param] = &[
    pos("msg", Ty::Any),
    pos("key", Ty::Any),
    opt("symbols", Ty::Any, Lit::None),
];

pub static ENCIPHER_BIFID: Op = Op::function(
    "encipher_bifid",
    "sympy.crypto.crypto.encipher_bifid",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    encipher_bifid,
);

pub static DECIPHER_BIFID: Op = Op::function(
    "decipher_bifid",
    "sympy.crypto.crypto.decipher_bifid",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    decipher_bifid,
);

/// The Polybius square of the distinct characters of `key` as a Matrix of
/// Symbols.
fn square(ctx: &Ctx<'_>, key: &str) -> Result<Value> {
    let chars = uniq(&key.chars().collect::<Vec<_>>());
    let n = square_side(chars.len())?;
    let data = chars
        .iter()
        .map(|c| ctx.core.symbol(&c.to_string()))
        .collect();
    Ok(matrix_owner::values::from_arc(Arc::new((
        Matrix::new(n, n, data),
        MatrixClass::MutableDense,
    ))))
}

pub static BIFID_SQUARE: Op = Op::function(
    "bifid_square",
    "sympy.crypto.crypto.bifid_square",
    &[pos("key", Ty::Any)],
    Ty::Any,
    |ctx, a| square(ctx, &joined(ctx, &a.value(0))?),
);

/// The uppercased message and key over a fixed alphabet: the message's
/// symbols, and the key padded with the rest of the alphabet.
fn keyed(ctx: &Ctx<'_>, msg: &Value, key: &Value, alphabet: &str) -> Result<(String, String)> {
    let msg = Value::str(&upper(ctx, msg)?);
    let key = Value::str(&upper(ctx, key)?);
    let p = prep(ctx, &msg, &key, &Value::None, Some(alphabet))?;
    let alp: Vec<char> = alphabet.chars().collect();
    Ok((p.msg.into_iter().collect(), padded(&p.key, &alp)?))
}

fn upper(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    match ctx.string_value(v) {
        Some(s) => Ok(s.to_uppercase()),
        None => Err(NativeError::Core(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'upper'",
            ctx.host.type_name(v)
        )))),
    }
}

/// `encipher_bifid(msg, "", key)` (or its inverse) after `keyed`.
fn fixed(ctx: &Ctx<'_>, a: &Args, alphabet: &str, decipher: bool) -> Result<Value> {
    let (msg, key) = keyed(ctx, &a.value(0), &a.value(1), alphabet)?;
    let p = prep(
        ctx,
        &Value::str(&msg),
        &empty(),
        &Value::str(&key),
        Some(BIFID10),
    )?;
    bifid(&p.msg, &positions(&[], &p.alp)?, decipher)
}

const MSG_KEY: &[crate::op::Param] = &[pos("msg", Ty::Any), pos("key", Ty::Any)];

pub static ENCIPHER_BIFID5: Op = Op::function(
    "encipher_bifid5",
    "sympy.crypto.crypto.encipher_bifid5",
    MSG_KEY,
    Ty::Any,
    |ctx, a| fixed(ctx, a, BIFID5, false),
);

pub static DECIPHER_BIFID5: Op = Op::function(
    "decipher_bifid5",
    "sympy.crypto.crypto.decipher_bifid5",
    MSG_KEY,
    Ty::Any,
    |ctx, a| fixed(ctx, a, BIFID5, true),
);

pub static ENCIPHER_BIFID6: Op = Op::function(
    "encipher_bifid6",
    "sympy.crypto.crypto.encipher_bifid6",
    MSG_KEY,
    Ty::Any,
    |ctx, a| fixed(ctx, a, BIFID6, false),
);

pub static DECIPHER_BIFID6: Op = Op::function(
    "decipher_bifid6",
    "sympy.crypto.crypto.decipher_bifid6",
    MSG_KEY,
    Ty::Any,
    |ctx, a| fixed(ctx, a, BIFID6, true),
);

fn fixed_square(ctx: &Ctx<'_>, a: &Args, alphabet: &str) -> Result<Value> {
    let key = a.value(0);
    if !ctx.truthy(&key)? {
        return square(ctx, alphabet);
    }
    let (_, key) = keyed(ctx, &empty(), &key, alphabet)?;
    square(ctx, &key)
}

pub static BIFID5_SQUARE: Op = Op::function(
    "bifid5_square",
    "sympy.crypto.crypto.bifid5_square",
    &[opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| fixed_square(ctx, a, BIFID5),
);

pub static BIFID6_SQUARE: Op = Op::function(
    "bifid6_square",
    "sympy.crypto.crypto.bifid6_square",
    &[opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| fixed_square(ctx, a, BIFID6),
);

//! Monoalphabetic and polyalphabetic substitution ciphers (shift, affine,
//! atbash, substitution, Vigenere) and the rail fence transposition.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive};

use super::{indices, map_chars, prep, string, translate};
use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{assertion, integer, list, text, type_error, unpack, zero_division};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn empty() -> Value {
    Value::str("")
}

/// `encipher_shift(msg, key, symbols)`.
fn shift(ctx: &Ctx<'_>, msg: &Value, key: &BigInt, symbols: &Value) -> Result<Value> {
    let p = prep(ctx, msg, &empty(), symbols, None)?;
    let n = p.alp.len();
    let k = key.mod_floor(&BigInt::from(n)).to_usize().unwrap_or(0);
    let shift = n - k;
    let rotated: Vec<char> = p.alp[shift..]
        .iter()
        .chain(&p.alp[..shift])
        .copied()
        .collect();
    Ok(text(map_chars(&p.msg, &rotated, &p.alp)))
}

/// The shift count: SymPy computes `key % len(alphabet)`, which is string
/// formatting for a `str` key.
fn shift_key(ctx: &Ctx<'_>, key: &Value) -> Result<BigInt> {
    if ctx.string_value(key).is_some() {
        return Err(type_error(
            "not all arguments converted during string formatting",
        ));
    }
    integer(ctx, key)
}

const MSG_KEY_SYMBOLS: &[crate::op::Param] = &[
    pos("msg", Ty::Any),
    pos("key", Ty::Any),
    opt("symbols", Ty::Any, Lit::None),
];

const MSG_SYMBOLS: &[crate::op::Param] = &[pos("msg", Ty::Any), opt("symbols", Ty::Any, Lit::None)];

pub static ENCIPHER_SHIFT: Op = Op::function(
    "encipher_shift",
    "sympy.crypto.crypto.encipher_shift",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    |ctx, a| shift(ctx, &a.value(0), &shift_key(ctx, &a.value(1))?, &a.value(2)),
);

pub static DECIPHER_SHIFT: Op = Op::function(
    "decipher_shift",
    "sympy.crypto.crypto.decipher_shift",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    |ctx, a| {
        shift(
            ctx,
            &a.value(0),
            &-shift_key(ctx, &a.value(1))?,
            &a.value(2),
        )
    },
);

pub static ENCIPHER_ROT13: Op = Op::function(
    "encipher_rot13",
    "sympy.crypto.crypto.encipher_rot13",
    MSG_SYMBOLS,
    Ty::Any,
    |ctx, a| shift(ctx, &a.value(0), &BigInt::from(13), &a.value(1)),
);

pub static DECIPHER_ROT13: Op = Op::function(
    "decipher_rot13",
    "sympy.crypto.crypto.decipher_rot13",
    MSG_SYMBOLS,
    Ty::Any,
    |ctx, a| shift(ctx, &a.value(0), &BigInt::from(-13), &a.value(1)),
);

/// `encipher_affine(msg, (a, b), symbols, _inverse)`.
fn affine(
    ctx: &Ctx<'_>,
    msg: &Value,
    a: BigInt,
    b: BigInt,
    symbols: &Value,
    inverse: bool,
) -> Result<Value> {
    let p = prep(ctx, msg, &empty(), symbols, None)?;
    let n = BigInt::from(p.alp.len());
    if !a.gcd(&n).is_one() {
        return Err(assertion());
    }
    let (a, b) = if inverse {
        let c = bela_ntheory::invert(&a, &n).unwrap_or_default();
        let d = -b * &c;
        (c, d)
    } else {
        (a, b)
    };
    let image: Vec<char> = (0..p.alp.len())
        .map(|i| {
            let j = (&a * BigInt::from(i) + &b).mod_floor(&n);
            p.alp[j.to_usize().unwrap_or(0)]
        })
        .collect();
    Ok(text(map_chars(&p.msg, &p.alp, &image)))
}

fn affine_key(ctx: &Ctx<'_>, key: &Value) -> Result<(BigInt, BigInt)> {
    let ab = unpack(ctx, key, 2)?;
    Ok((integer(ctx, &ab[0])?, integer(ctx, &ab[1])?))
}

pub static ENCIPHER_AFFINE: Op = Op::function(
    "encipher_affine",
    "sympy.crypto.crypto.encipher_affine",
    &[
        pos("msg", Ty::Any),
        pos("key", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("_inverse", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let (x, y) = affine_key(ctx, &a.value(1))?;
        let inverse = ctx.truthy(&a.value(3))?;
        affine(ctx, &a.value(0), x, y, &a.value(2), inverse)
    },
);

pub static DECIPHER_AFFINE: Op = Op::function(
    "decipher_affine",
    "sympy.crypto.crypto.decipher_affine",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    |ctx, a| {
        let (x, y) = affine_key(ctx, &a.value(1))?;
        affine(ctx, &a.value(0), x, y, &a.value(2), true)
    },
);

pub static ENCIPHER_ATBASH: Op = Op::function(
    "encipher_atbash",
    "sympy.crypto.crypto.encipher_atbash",
    MSG_SYMBOLS,
    Ty::Any,
    |ctx, a| {
        affine(
            ctx,
            &a.value(0),
            BigInt::from(25),
            BigInt::from(25),
            &a.value(1),
            false,
        )
    },
);

pub static DECIPHER_ATBASH: Op = Op::function(
    "decipher_atbash",
    "sympy.crypto.crypto.decipher_atbash",
    MSG_SYMBOLS,
    Ty::Any,
    |ctx, a| {
        affine(
            ctx,
            &a.value(0),
            BigInt::from(25),
            BigInt::from(25),
            &a.value(1),
            true,
        )
    },
);

pub static ENCIPHER_SUBSTITUTION: Op = Op::function(
    "encipher_substitution",
    "sympy.crypto.crypto.encipher_substitution",
    &[
        pos("msg", Ty::Any),
        pos("old", Ty::Any),
        opt("new", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let msg = string(ctx, &a.value(0))?;
        Ok(text(translate(
            ctx,
            &msg,
            &a.value(1),
            &a.value(2),
            &Value::None,
        )?))
    },
);

fn vigenere(ctx: &Ctx<'_>, a: &Args, decipher: bool) -> Result<Value> {
    let p = prep(ctx, &a.value(0), &a.value(1), &a.value(2), None)?;
    let index = indices(&p.alp);
    let key: Vec<usize> = p.key.iter().map(|c| index[c]).collect();
    let msg: Vec<usize> = p.msg.iter().map(|c| index[c]).collect();
    if !msg.is_empty() && key.is_empty() {
        return Err(zero_division(bela_core::cpython::zero_division_message(
            "integer modulo by zero",
        )));
    }
    let n = if decipher { p.alp.len() } else { index.len() };
    let out = bela_ntheory::vigenere(&msg, &key, n, decipher);
    Ok(text(out.into_iter().map(|i| p.alp[i]).collect::<String>()))
}

pub static ENCIPHER_VIGENERE: Op = Op::function(
    "encipher_vigenere",
    "sympy.crypto.crypto.encipher_vigenere",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    |ctx, a| vigenere(ctx, a, false),
);

pub static DECIPHER_VIGENERE: Op = Op::function(
    "decipher_vigenere",
    "sympy.crypto.crypto.decipher_vigenere",
    MSG_KEY_SYMBOLS,
    Ty::Any,
    |ctx, a| vigenere(ctx, a, true),
);

/// The zigzag reading order of `n` symbols over `rails` rows.
fn railfence_order(ctx: &Ctx<'_>, n: usize, rails: &Value) -> Result<Vec<usize>> {
    let rails = integer(ctx, rails)?;
    let rails = if rails.is_negative() {
        // range(negative) is empty even if the endpoint does not fit.
        0
    } else {
        rails.to_isize().ok_or_else(|| {
            NativeError::Core(bela_core::Error::Overflow(
                "Python int too large to convert to C ssize_t".into(),
            ))
        })? as usize
    };
    // The first n positions do not zigzag when there are at least n
    // rails. Ignore unused rows instead of allocating them.
    bela_ntheory::railfence_order(n, rails.min(n) as i64)
        .ok_or(NativeError::Core(bela_core::Error::StopIteration))
}

/// The items of the message as texts (`list(message)`).
fn pieces(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<String>> {
    list(ctx, v)?
        .iter()
        .map(|x| {
            ctx.string_value(x).ok_or_else(|| {
                type_error(format!(
                    "sequence item 0: expected str instance, {} found",
                    ctx.host.type_name(x)
                ))
            })
        })
        .collect()
}

pub static ENCIPHER_RAILFENCE: Op = Op::function(
    "encipher_railfence",
    "sympy.crypto.crypto.encipher_railfence",
    &[pos("message", Ty::Any), pos("rails", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let message = pieces(ctx, &a.value(0))?;
        let order = railfence_order(ctx, message.len(), &a.value(1))?;
        Ok(text(
            order
                .into_iter()
                .map(|i| message[i].as_str())
                .collect::<String>(),
        ))
    },
);

pub static DECIPHER_RAILFENCE: Op = Op::function(
    "decipher_railfence",
    "sympy.crypto.crypto.decipher_railfence",
    &[pos("ciphertext", Ty::Any), pos("rails", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let cipher = pieces(ctx, &a.value(0))?;
        let order = railfence_order(ctx, cipher.len(), &a.value(1))?;
        let mut res = vec![String::new(); cipher.len()];
        for (i, c) in order.into_iter().zip(cipher) {
            res[i] = c;
        }
        Ok(text(res.concat()))
    },
);

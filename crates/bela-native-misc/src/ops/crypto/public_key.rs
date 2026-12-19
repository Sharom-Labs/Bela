//! Public-key schemes on residues: ElGamal, Diffie-Hellman key exchange,
//! Goldwasser-Micali and Blum-Goldwasser.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{FromPrimitive, One, Signed, ToPrimitive, Zero};
use bela_ntheory::rng::PyRandom;

use super::{pow_mod, py_mod};
use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{
    int_like, int_val, integer, ints, list, unpack, value_error, zero_division,
};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// SymPy's `_randrange(seed)` / `_randint(seed)`: the module generator
/// (`None`), a generator seeded with an int, or values drawn in order from
/// a list (skipping those out of range).
pub enum Rand {
    Host,
    Seeded(Box<PyRandom>),
    Sequence(Vec<BigInt>),
}

impl Rand {
    pub fn new(ctx: &Ctx<'_>, seed: &Value, name: &str) -> Result<Rand> {
        match seed {
            Value::None => Ok(Rand::Host),
            Value::Int(n) => Ok(Rand::Seeded(Box::new(PyRandom::new(&n.to_big())))),
            Value::Bool(b) => Ok(Rand::Seeded(Box::new(PyRandom::new(&BigInt::from(
                u8::from(*b),
            ))))),
            Value::List(xs) | Value::Tuple(xs) => {
                let mut seq = xs
                    .iter()
                    .map(|x| integer(ctx, x))
                    .collect::<Result<Vec<_>>>()?;
                seq.reverse();
                Ok(Rand::Sequence(seq))
            }
            _ => Err(value_error(format!("{name} got an unexpected seed"))),
        }
    }

    /// A value in `[a, b]`.
    fn draw(&mut self, ctx: &Ctx<'_>, a: &BigInt, b: &BigInt, name: &str) -> Result<BigInt> {
        match self {
            Rand::Host => ctx.host.randint(a, b),
            Rand::Seeded(r) => {
                if a > b {
                    return Err(value_error(format!(
                        "empty range in randrange({a}, {})",
                        b + 1
                    )));
                }
                Ok(r.randint(a, b))
            }
            Rand::Sequence(seq) => {
                if a > b {
                    return Err(value_error(format!("{name} got empty range")));
                }
                loop {
                    let x = seq
                        .pop()
                        .ok_or_else(|| value_error(format!("{name} sequence was too short")))?;
                    if *a <= x && x <= *b {
                        return Ok(x);
                    }
                }
            }
        }
    }

    /// `randrange(a, b)`.
    pub fn range(&mut self, ctx: &Ctx<'_>, a: &BigInt, b: &BigInt) -> Result<BigInt> {
        self.draw(ctx, a, &(b - 1), "_randrange")
    }

    /// `randint(a, b)`.
    pub fn int(&mut self, ctx: &Ctx<'_>, a: &BigInt, b: &BigInt) -> Result<BigInt> {
        self.draw(ctx, a, b, "_randint")
    }
}

fn two() -> BigInt {
    BigInt::from(2)
}

/// `(p, primitive_root(p))` for the prime after `2**digit`.
fn prime_and_root(ctx: &Ctx<'_>, digit: &Value) -> Result<(BigInt, BigInt)> {
    let digit = integer(ctx, digit)?
        .to_u32()
        .ok_or_else(|| value_error("digit should be a non-negative integer"))?;
    let p = bela_ntheory::nextprime(&(BigInt::one() << digit));
    let root = bela_ntheory::primitive_root(&p)
        .map_err(value_error)?
        .unwrap_or_default();
    Ok((p, root))
}

fn triple(x: BigInt, y: BigInt, z: BigInt) -> Value {
    Value::Tuple(vec![int_val(x), int_val(y), int_val(z)])
}

/// The three integers of a key, and the values they came from.
fn key3(ctx: &Ctx<'_>, v: &Value) -> Result<(Vec<Value>, [BigInt; 3])> {
    let items = unpack(ctx, v, 3)?;
    let ns = [
        integer(ctx, &items[0])?,
        integer(ctx, &items[1])?,
        integer(ctx, &items[2])?,
    ];
    Ok((items, ns))
}

fn key2(ctx: &Ctx<'_>, v: &Value) -> Result<(Vec<Value>, [BigInt; 2])> {
    let items = unpack(ctx, v, 2)?;
    let ns = [integer(ctx, &items[0])?, integer(ctx, &items[1])?];
    Ok((items, ns))
}

const DIGIT_SEED: &[crate::op::Param] = &[
    opt("digit", Ty::Any, Lit::Int(10)),
    opt("seed", Ty::Any, Lit::None),
];

fn elgamal_private_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut rand = Rand::new(ctx, &a.value(1), "_randrange")?;
    let (p, root) = prime_and_root(ctx, &a.value(0))?;
    let d = rand.range(ctx, &two(), &p)?;
    Ok(triple(p, root, d))
}

pub static ELGAMAL_PRIVATE_KEY: Op = Op::function(
    "elgamal_private_key",
    "sympy.crypto.crypto.elgamal_private_key",
    DIGIT_SEED,
    Ty::Any,
    elgamal_private_key,
);

fn dh_private_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, root) = prime_and_root(ctx, &a.value(0))?;
    let mut rand = Rand::new(ctx, &a.value(1), "_randrange")?;
    let d = rand.range(ctx, &two(), &p)?;
    Ok(triple(p, root, d))
}

pub static DH_PRIVATE_KEY: Op = Op::function(
    "dh_private_key",
    "sympy.crypto.crypto.dh_private_key",
    DIGIT_SEED,
    Ty::Any,
    dh_private_key,
);

/// `(p, r, pow(r, e, p))` of the key `(p, r, e)`.
fn public_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (items, [p, r, e]) = key3(ctx, &a.value(0))?;
    let operands: Vec<&Value> = items.iter().collect();
    Ok(Value::Tuple(vec![
        items[0].clone(),
        items[1].clone(),
        int_like(ctx, pow_mod(&r, &e, &p)?, &operands),
    ]))
}

pub static ELGAMAL_PUBLIC_KEY: Op = Op::function(
    "elgamal_public_key",
    "sympy.crypto.crypto.elgamal_public_key",
    &[pos("key", Ty::Any)],
    Ty::Any,
    public_key,
);

pub static DH_PUBLIC_KEY: Op = Op::function(
    "dh_public_key",
    "sympy.crypto.crypto.dh_public_key",
    &[pos("key", Ty::Any)],
    Ty::Any,
    public_key,
);

fn encipher_elgamal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let message = a.value(0);
    let i = integer(ctx, &message)?;
    let (items, [p, r, e]) = key3(ctx, &a.value(1))?;
    if i.is_negative() || i >= p {
        return Err(value_error(format!(
            "Message ({i}) should be in range({p})"
        )));
    }
    let mut rand = Rand::new(ctx, &a.value(2), "_randrange")?;
    let x = rand.range(ctx, &two(), &p)?;
    let mut operands: Vec<&Value> = items.iter().collect();
    let c1 = int_like(ctx, pow_mod(&r, &x, &p)?, &operands);
    operands.push(&message);
    let c2 = int_like(ctx, py_mod(&(i * pow_mod(&e, &x, &p)?), &p)?, &operands);
    Ok(Value::Tuple(vec![c1, c2]))
}

pub static ENCIPHER_ELGAMAL: Op = Op::function(
    "encipher_elgamal",
    "sympy.crypto.crypto.encipher_elgamal",
    &[
        pos("i", Ty::Any),
        pos("key", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    encipher_elgamal,
);

fn decipher_elgamal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (key, [p, _, d]) = key3(ctx, &a.value(1))?;
    let (msg, [c1, c2]) = key2(ctx, &a.value(0))?;
    let u = pow_mod(&c1, &-d, &p)?;
    let operands: Vec<&Value> = key.iter().chain(&msg).collect();
    Ok(int_like(ctx, py_mod(&(u * c2), &p)?, &operands))
}

pub static DECIPHER_ELGAMAL: Op = Op::function(
    "decipher_elgamal",
    "sympy.crypto.crypto.decipher_elgamal",
    &[pos("msg", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    decipher_elgamal,
);

fn dh_shared_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (key, [p, _, x]) = key3(ctx, &a.value(0))?;
    let bv = a.value(1);
    let b = integer(ctx, &bv)?;
    if b <= BigInt::one() || b >= p {
        return Err(value_error(format!(
            "\nValue of b should be greater 1 and less than prime {p}."
        )));
    }
    let mut operands: Vec<&Value> = key.iter().collect();
    operands.push(&bv);
    Ok(int_like(ctx, pow_mod(&x, &b, &p)?, &operands))
}

pub static DH_SHARED_KEY: Op = Op::function(
    "dh_shared_key",
    "sympy.crypto.crypto.dh_shared_key",
    &[pos("key", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    dh_shared_key,
);

/// SymPy's `_legendre(a, p)`.
fn legendre(a: &BigInt, p: &BigInt) -> Result<i8> {
    // Round down before modular exponentiation, including for invalid
    // negative moduli whose exponent is a negative half-integer.
    let exponent = (p - BigInt::one()).div_floor(&two());
    let sig = pow_mod(a, &exponent, p)?;
    Ok(if sig.is_one() {
        1
    } else if sig.is_zero() {
        0
    } else {
        -1
    })
}

/// The checked Goldwasser-Micali primes.
fn gm_primes(ctx: &Ctx<'_>, a: &Args) -> Result<(BigInt, BigInt)> {
    let p = integer(ctx, &a.value(0))?;
    let q = integer(ctx, &a.value(1))?;
    if p == q {
        return Err(value_error(format!(
            "expected distinct primes, got two copies of {p}"
        )));
    }
    if !bela_ntheory::isprime(&p) || !bela_ntheory::isprime(&q) {
        return Err(value_error(format!(
            "first two arguments must be prime, got {p} of {q}"
        )));
    }
    if p == two() || q == two() {
        return Err(value_error(format!(
            "first two arguments must not be even, got {p} of {q}"
        )));
    }
    Ok((p, q))
}

pub static GM_PRIVATE_KEY: Op = Op::function(
    "gm_private_key",
    "sympy.crypto.crypto.gm_private_key",
    &[
        pos("p", Ty::Any),
        pos("q", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        gm_primes(ctx, a)?;
        Ok(Value::Tuple(vec![a.value(0), a.value(1)]))
    },
);

fn gm_public_key(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, q) = gm_primes(ctx, a)?;
    let n = &p * &q;
    let (pv, qv, given) = (a.value(0), a.value(1), a.value(2));
    let modulus = int_like(ctx, n.clone(), &[&pv, &qv]);
    if matches!(given, Value::None) {
        let mut rand = Rand::new(ctx, &a.value(3), "_randrange")?;
        loop {
            let x = rand.range(ctx, &BigInt::zero(), &n)?;
            if legendre(&x, &p)? == -1 && legendre(&x, &q)? == -1 {
                return Ok(Value::Tuple(vec![int_val(x), modulus]));
            }
        }
    }
    let x = integer(ctx, &given)?;
    if legendre(&x, &p)? != -1 || legendre(&x, &q)? != -1 {
        return Ok(Value::Bool(false));
    }
    Ok(Value::Tuple(vec![given, modulus]))
}

pub static GM_PUBLIC_KEY: Op = Op::function(
    "gm_public_key",
    "sympy.crypto.crypto.gm_public_key",
    &[
        pos("p", Ty::Any),
        pos("q", Ty::Any),
        opt("a", Ty::Any, Lit::None),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    gm_public_key,
);

/// The bits of a non-negative integer, least significant first.
fn bits(i: &BigInt) -> Result<Vec<bool>> {
    if i.is_negative() {
        return Err(value_error(format!(
            "message must be a non-negative integer: got {i} instead"
        )));
    }
    let mut out = Vec::new();
    let mut i = i.clone();
    while i.is_positive() {
        out.push(i.is_odd());
        i >>= 1;
    }
    Ok(out)
}

fn encipher_gm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let bits = bits(&integer(ctx, &a.value(0))?)?;
    let (key, [x, n]) = key2(ctx, &a.value(1))?;
    if bits.is_empty() {
        return Ok(Value::List(vec![]));
    }
    let mut rand = Rand::new(ctx, &a.value(2), "_randrange")?;
    let operands: Vec<&Value> = key.iter().collect();
    let mut out = Vec::with_capacity(bits.len());
    for bit in bits.into_iter().rev() {
        let y = loop {
            let y = rand.range(ctx, &BigInt::zero(), &n)?;
            if y.gcd(&n).is_one() {
                break y;
            }
        };
        let factor = if bit { x.clone() } else { BigInt::one() };
        out.push(int_like(ctx, py_mod(&(&y * &y * factor), &n)?, &operands));
    }
    Ok(Value::List(out))
}

pub static ENCIPHER_GM: Op = Op::function(
    "encipher_gm",
    "sympy.crypto.crypto.encipher_gm",
    &[
        pos("i", Ty::Any),
        pos("key", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    encipher_gm,
);

fn decipher_gm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (_, [p, q]) = key2(ctx, &a.value(1))?;
    let mut m = BigInt::zero();
    for c in list(ctx, &a.value(0))? {
        let c = integer(ctx, &c)?;
        // Evaluate both residue tests. A nonresidue on the first side must
        // not mask a failure to evaluate the second side.
        let first = legendre(&c, &p)?;
        let second = legendre(&c, &q)?;
        let residue = first > 0 && second > 0;
        m <<= 1;
        if !residue {
            m += 1;
        }
    }
    Ok(int_val(m))
}

pub static DECIPHER_GM: Op = Op::function(
    "decipher_gm",
    "sympy.crypto.crypto.decipher_gm",
    &[pos("message", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    decipher_gm,
);

/// The checked Blum-Goldwasser primes.
fn bg_primes(ctx: &Ctx<'_>, a: &Args) -> Result<(BigInt, BigInt)> {
    let p = integer(ctx, &a.value(0))?;
    let q = integer(ctx, &a.value(1))?;
    if !bela_ntheory::isprime(&p) || !bela_ntheory::isprime(&q) {
        return Err(value_error(format!(
            "the two arguments must be prime, got {p} and {q}"
        )));
    }
    if p == q {
        return Err(value_error(format!(
            "the two arguments must be distinct, got two copies of {p}. "
        )));
    }
    let four = BigInt::from(4);
    if !(&p - BigInt::from(3)).mod_floor(&four).is_zero()
        || !(&q - BigInt::from(3)).mod_floor(&four).is_zero()
    {
        return Err(value_error(format!(
            "the two arguments must be congruent to 3 mod 4, got {p} and {q}"
        )));
    }
    Ok((p, q))
}

pub static BG_PRIVATE_KEY: Op = Op::function(
    "bg_private_key",
    "sympy.crypto.crypto.bg_private_key",
    &[pos("p", Ty::Any), pos("q", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        bg_primes(ctx, a)?;
        Ok(Value::Tuple(vec![a.value(0), a.value(1)]))
    },
);

pub static BG_PUBLIC_KEY: Op = Op::function(
    "bg_public_key",
    "sympy.crypto.crypto.bg_public_key",
    &[pos("p", Ty::Any), pos("q", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (p, q) = bg_primes(ctx, a)?;
        Ok(int_like(ctx, p * q, &[&a.value(0), &a.value(1)]))
    },
);

fn encipher_bg(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut message = bits(&integer(ctx, &a.value(0))?)?;
    message.reverse();
    let kv = a.value(1);
    let key = integer(ctx, &kv)?;
    let mut rand = Rand::new(ctx, &a.value(2), "_randint")?;
    let r = rand.int(ctx, &two(), &(&key - 1))?;
    let mut x = py_mod(&(&r * &r), &key)?;
    let x_l = pow_mod(&x, &(BigInt::one() << message.len()), &key)?;
    let mut out = Vec::with_capacity(message.len());
    for bit in message {
        out.push(BigInt::from(u8::from(bit ^ x.is_odd())));
        x = py_mod(&(&x * &x), &key)?;
    }
    Ok(Value::Tuple(vec![ints(out), int_val(x_l)]))
}

pub static ENCIPHER_BG: Op = Op::function(
    "encipher_bg",
    "sympy.crypto.crypto.encipher_bg",
    &[
        pos("i", Ty::Any),
        pos("key", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    encipher_bg,
);

/// `int(((p + 1)/4)**L)`: Python floats for `int` operands (as SymPy
/// computes it), exact otherwise.
fn quarter_power(v: &Value, p: &BigInt, len: usize) -> Result<BigInt> {
    if matches!(v, Value::Int(_)) {
        let base = (p + BigInt::from(1)).to_f64().unwrap_or(f64::INFINITY) / 4.0;
        let power = base.powf(len as f64);
        return BigInt::from_f64(power.trunc()).ok_or_else(|| {
            NativeError::Core(bela_core::Error::Overflow(
                "(34, 'Result too large')".into(),
            ))
        });
    }
    let quarter: BigInt = (p + BigInt::from(1)) / BigInt::from(4);
    Ok(quarter.pow(len as u32))
}

fn decipher_bg(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (key, [p, q]) = key2(ctx, &a.value(1))?;
    let message = unpack(ctx, &a.value(0), 2)?;
    let encrypted = list(ctx, &message[0])?
        .iter()
        .map(|b| integer(ctx, b))
        .collect::<Result<Vec<_>>>()?;
    let y = integer(ctx, &message[1])?;
    let public = &p * &q;
    let len = encrypted.len();
    let r_p = pow_mod(&y, &quarter_power(&key[0], &p, len)?, &p)?;
    let r_q = pow_mod(&y, &quarter_power(&key[1], &q, len)?, &q)?;
    let minus_one = BigInt::from(-1);
    // The CRT step calls invert, which reports a missing inverse as
    // division by zero. Both moduli already passed the modular powers.
    let invert = |a, modulus| {
        pow_mod(a, &minus_one, modulus).map_err(|_| zero_division("invert() no inverse exists"))
    };
    let mut x = py_mod(
        &(&q * invert(&q, &p)? * r_p + &p * invert(&p, &q)? * r_q),
        &public,
    )?;
    let mut original = BigInt::zero();
    for m in encrypted {
        original *= 2;
        original += m ^ BigInt::from(u8::from(x.is_odd()));
        x = py_mod(&(&x * &x), &public)?;
    }
    Ok(int_val(original))
}

pub static DECIPHER_BG: Op = Op::function(
    "decipher_bg",
    "sympy.crypto.crypto.decipher_bg",
    &[pos("message", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    decipher_bg,
);

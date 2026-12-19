//! RSA enciphering by modular powers (with the Chinese remainder theorem
//! when the factors of the modulus are given) and the toy "Kid RSA".

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Zero};

use super::{pow_mod, py_mod};
use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{int_like, integer, list, unpack, value_error, zero_division};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `i**d mod n` for the key `(n, d)`; by the Chinese remainder theorem
/// when `factors` are pairwise coprime with product `n`.
fn rsa(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let message = a.value(0);
    let key = a.given(1).expect("required RSA key");
    // Plain integers and a genuine tuple cannot override iteration or pow.
    // Keep the shared modular arithmetic and the ordinary integer result.
    if a.given(2).is_none_or(|value| matches!(value, Value::None))
        && matches!(message, Value::Int(_) | Value::Foreign(_))
        && matches!(key, Value::Tuple(_) | Value::Foreign(_))
        && let Some(i) = ctx.host.exact_integer(&message)?
        && let Some(key) = ctx.host.exact_integer_tuple(key)?
        && let [n, d] = key.as_slice()
    {
        return Ok(int_like(
            ctx,
            pow_mod(&i.to_big(), &d.to_big(), &n.to_big())?,
            &[],
        ));
    }
    if matches!(message, Value::Foreign(_))
        && !matches!(
            ctx.host.type_name(&message).as_str(),
            "int" | "bool" | "Integer" | "Zero" | "One" | "NegativeOne"
        )
    {
        let key = unpack(ctx, &a.value(1), 2)?;
        return ctx.host.call_method_preserving(
            &message,
            "__pow__",
            vec![key[1].clone(), key[0].clone()],
            vec![],
        );
    }
    let i = integer(ctx, &message)?;
    let key = unpack(ctx, &a.value(1), 2)?;
    let (n, d) = (integer(ctx, &key[0])?, integer(ctx, &key[1])?);
    let given = a.value(2);
    let operands = [&message, &key[0], &key[1]];
    if ctx.truthy(&given)? {
        let factors = list(ctx, &given)?
            .iter()
            .map(|f| integer(ctx, f))
            .collect::<Result<Vec<_>>>()?;
        let product: BigInt = factors.iter().product();
        let coprime = factors
            .iter()
            .enumerate()
            .all(|(j, f)| factors[j + 1..].iter().all(|g| f.gcd(g).is_one()));
        if product == n && coprime {
            let residues = factors
                .iter()
                .map(|p| pow_mod(&i, &d, p))
                .collect::<Result<Vec<_>>>()?;
            let (x, _) =
                bela_ntheory::crt(&factors, &residues).ok_or_else(|| value_error("CRT failed"))?;
            return Ok(int_like(ctx, x, &[]));
        }
    }
    Ok(int_like(ctx, pow_mod(&i, &d, &n)?, &operands))
}

const I_KEY_FACTORS: &[crate::op::Param] = &[
    pos("i", Ty::Any),
    pos("key", Ty::Any),
    opt("factors", Ty::Any, Lit::None),
];

pub static ENCIPHER_RSA: Op = Op::function(
    "encipher_rsa",
    "sympy.crypto.crypto.encipher_rsa",
    I_KEY_FACTORS,
    Ty::Any,
    rsa,
)
.borrow_objects();

pub static DECIPHER_RSA: Op = Op::function(
    "decipher_rsa",
    "sympy.crypto.crypto.decipher_rsa",
    I_KEY_FACTORS,
    Ty::Any,
    rsa,
)
.borrow_objects();

/// SymPy's Kid RSA numbers `(n, e, d)`.
fn kid_rsa(ctx: &Ctx<'_>, a: &Args) -> Result<(BigInt, BigInt, BigInt)> {
    let x = integer(ctx, &a.value(0))?;
    let y = integer(ctx, &a.value(1))?;
    let big_a = integer(ctx, &a.value(2))?;
    let big_b = integer(ctx, &a.value(3))?;
    let m: BigInt = &x * &y - 1;
    let e = big_a * &m + x;
    let d = big_b * &m + y;
    if m.is_zero() {
        return Err(zero_division(bela_core::cpython::zero_division_message(
            "integer division or modulo by zero",
        )));
    }
    let n = (&e * &d - BigInt::from(1)).div_floor(&m);
    Ok((n, e, d))
}

fn pair(ctx: &Ctx<'_>, a: &Args, x: BigInt, y: BigInt) -> Value {
    let values = [a.value(0), a.value(1), a.value(2), a.value(3)];
    let operands: Vec<&Value> = values.iter().collect();
    Value::Tuple(vec![
        int_like(ctx, x, &operands),
        int_like(ctx, y, &operands),
    ])
}

const KID_KEY: &[crate::op::Param] = &[
    pos("a", Ty::Any),
    pos("b", Ty::Any),
    pos("A", Ty::Any),
    pos("B", Ty::Any),
];

pub static KID_RSA_PUBLIC_KEY: Op = Op::function(
    "kid_rsa_public_key",
    "sympy.crypto.crypto.kid_rsa_public_key",
    KID_KEY,
    Ty::Any,
    |ctx, a| {
        let (n, e, _) = kid_rsa(ctx, a)?;
        Ok(pair(ctx, a, n, e))
    },
);

pub static KID_RSA_PRIVATE_KEY: Op = Op::function(
    "kid_rsa_private_key",
    "sympy.crypto.crypto.kid_rsa_private_key",
    KID_KEY,
    Ty::Any,
    |ctx, a| {
        let (n, _, d) = kid_rsa(ctx, a)?;
        Ok(pair(ctx, a, n, d))
    },
);

/// `msg*e % n` for the key `(n, e)`.
fn kid(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let message = a.value(0);
    let key = unpack(ctx, &a.value(1), 2)?;
    let (n, e) = (integer(ctx, &key[0])?, integer(ctx, &key[1])?);
    let product = integer(ctx, &message)? * e;
    Ok(int_like(
        ctx,
        py_mod(&product, &n)?,
        &[&message, &key[0], &key[1]],
    ))
}

const MSG_KEY: &[crate::op::Param] = &[pos("msg", Ty::Any), pos("key", Ty::Any)];

pub static ENCIPHER_KID_RSA: Op = Op::function(
    "encipher_kid_rsa",
    "sympy.crypto.crypto.encipher_kid_rsa",
    MSG_KEY,
    Ty::Any,
    kid,
);

pub static DECIPHER_KID_RSA: Op = Op::function(
    "decipher_kid_rsa",
    "sympy.crypto.crypto.decipher_kid_rsa",
    MSG_KEY,
    Ty::Any,
    kid,
);

/// RSA key construction: factor composite inputs, choose the totient and
/// invert the exponent. Only warning delivery is a runtime service.
fn rsa_key(ctx: &Ctx<'_>, a: &Args, private: bool) -> Result<Value> {
    use crate::context::readers::{int_val, type_error};
    use crate::integer_input::as_int;
    let mut totient = Value::str("Euler");
    let mut index = Value::None;
    let mut multipower = Value::None;
    for (name, value) in &a.varkw {
        match name.as_str() {
            "totient" => totient = value.clone(),
            "index" => index = value.clone(),
            "multipower" => multipower = value.clone(),
            "public" | "private" => {
                return Err(type_error(format!(
                    "sympy.crypto.crypto._rsa_key() got multiple values for keyword argument '{name}'"
                )));
            }
            _ => {
                return Err(type_error(format!(
                    "_rsa_key() got an unexpected keyword argument '{name}'"
                )));
            }
        }
    }
    if a.varargs.len() < 2 {
        return Ok(Value::Bool(false));
    }
    let carmichael = ctx.host.eq(&totient, &Value::str("Carmichael"))?;
    if !carmichael && !ctx.host.eq(&totient, &Value::str("Euler"))? {
        return Err(value_error(format!(
            "The argument totient={} should either be 'Euler', 'Carmichalel'.",
            ctx.host.to_str(&totient)?
        )));
    }
    let index = if index.is_none() {
        None
    } else {
        let i = as_int(ctx, &index)?;
        if !carmichael {
            return Err(value_error(
                "Setting the 'index' keyword argument requires totientnotation to be specified as 'Carmichael'.",
            ));
        }
        Some(i)
    };
    let original = &a.varargs[..a.varargs.len() - 1];
    let mut primes = original
        .iter()
        .map(|p| as_int(ctx, p))
        .collect::<Result<Vec<_>>>()?;
    let factored = !primes.iter().all(bela_ntheory::isprime);
    if factored {
        primes = primes
            .iter()
            .flat_map(|p| {
                bela_ntheory::factorint(p)
                    .into_iter()
                    .flat_map(|(p, k)| std::iter::repeat_n(p, k as usize))
            })
            .collect();
    }
    if primes.is_empty() {
        return Err(type_error(
            "reduce() of empty iterable with no initial value",
        ));
    }
    let n: BigInt = primes.iter().product();
    let mut tally: Vec<(BigInt, u32)> = vec![];
    for p in &primes {
        if let Some((_, k)) = tally.iter_mut().find(|(q, _)| p == q) {
            *k += 1;
        } else {
            tally.push((p.clone(), 1));
        }
    }
    if tally.iter().any(|(_, k)| *k != 1) && !ctx.truthy(&multipower)? {
        let operands = if factored {
            Value::List(primes.iter().cloned().map(int_val).collect())
        } else {
            Value::Tuple(original.to_vec())
        };
        let warning = format!(
            "Non-distinctive primes found in the factors {}. The cipher may not be decryptable for some numbers in the complete residue system Z[{n}], but the cipher can still be valid if you restrict the domain to be the reduced residue system Z*[{n}]. You can pass the flag multipower=True if you want to suppress this warning.",
            ctx.host.to_str(&operands)?
        );
        ctx.host.warning(
            "sympy_bela.crypto.alphabet",
            "NonInvertibleCipherWarning",
            &warning,
            1,
        )?;
    }
    let phi = if carmichael {
        bela_ntheory::reduced_totient_from_factors(&tally)
    } else {
        bela_ntheory::totient_from_factors(&tally)
    };
    let exponent = a.varargs.last().unwrap();
    let e = integer(ctx, exponent)?;
    if !e.gcd(&phi).is_one() {
        return Ok(Value::Bool(false));
    }
    let power = if private {
        let inverse =
            bela_ntheory::invert(&e, &phi).ok_or_else(|| value_error("inverse does not exist"))?;
        if phi.is_zero() {
            inverse
        } else {
            inverse.mod_floor(&phi)
        }
    } else if index.is_some() {
        e.mod_floor(&phi)
    } else {
        e
    };
    if !private && index.is_none() {
        return Ok(Value::Tuple(vec![
            int_like(ctx, n, &original.iter().collect::<Vec<_>>()),
            exponent.clone(),
        ]));
    }
    let power = power + index.unwrap_or_default() * phi;
    Ok(Value::Tuple(vec![
        int_like(ctx, n, &original.iter().collect::<Vec<_>>()),
        if private {
            int_val(power)
        } else {
            int_like(ctx, power, &[exponent])
        },
    ]))
}

pub static RSA_PUBLIC_KEY: Op = Op::function(
    "rsa_public_key",
    "sympy.crypto.crypto.rsa_public_key",
    &[
        crate::op::varargs("args", Ty::Any),
        crate::op::varkw("kwargs"),
    ],
    Ty::Any,
    |ctx, a| rsa_key(ctx, a, false),
);
pub static RSA_PRIVATE_KEY: Op = Op::function(
    "rsa_private_key",
    "sympy.crypto.crypto.rsa_private_key",
    &[
        crate::op::varargs("args", Ty::Any),
        crate::op::varkw("kwargs"),
    ],
    Ty::Any,
    |ctx, a| rsa_key(ctx, a, true),
);

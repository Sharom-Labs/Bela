//! `sympy.external`: the pure-Python integer functions of
//! `sympy.external.ntheory` (SymPy's stand-ins for gmpy2), on the kernels
//! of `bela_ntheory`, and `importtools.version_tuple`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_ntheory::{primetest as pt, util};

use crate::bind::Args;
use crate::context::Ctx;
use crate::context::readers::{int_val, integer, str_of, type_error, value_error, zero_division};
use crate::error::Result;
use crate::op::{Lit, Op, Param, Ty, opt, pos};
use crate::value::Value;

fn arg(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<BigInt> {
    integer(ctx, &a.value(i))
}

/// Python's `int(x)` of the arguments `mlib` receives.
fn int_arg(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<BigInt> {
    let v = a.value(i);
    match crate::context::readers::exact_int(&v) {
        Some(n) => Ok(n),
        None => Ok(ctx.host.int(&v)?.to_big()),
    }
}

fn pair(x: BigInt, y: BigInt) -> Value {
    Value::Tuple(vec![int_val(x), int_val(y)])
}

fn negative_shift() -> crate::error::NativeError {
    value_error("negative shift count")
}

/// `bit_scan1(x, n)` for nonzero `x`: the lowest set bit at or above `n`.
fn scan1(x: &BigInt, n: &BigInt) -> Result<Value> {
    if x.is_zero() {
        return Ok(Value::None);
    }
    if n.is_negative() {
        return Err(negative_shift());
    }
    let Some(shift) = n.to_u64() else {
        // Every bit of a positive `x` is below `n`; a negative one is all
        // ones from there on.
        return if x.is_negative() {
            Ok(int_val(n.clone()))
        } else {
            Err(negative_shift())
        };
    };
    let y: BigInt = x >> shift;
    if y.is_zero() {
        return Err(negative_shift());
    }
    Ok(int_val(BigInt::from(util::bit_scan1(&y)) + n))
}

const X_N: &[Param] = &[pos("x", Ty::Any), opt("n", Ty::Any, Lit::Int(0))];
const X: &[Param] = &[pos("x", Ty::Any)];
const X_Y: &[Param] = &[pos("x", Ty::Any), pos("y", Ty::Any)];
const N: &[Param] = &[pos("n", Ty::Any)];
const N_A: &[Param] = &[pos("n", Ty::Any), pos("a", Ty::Any)];
const N_P_Q: &[Param] = &[pos("n", Ty::Any), pos("p", Ty::Any), pos("q", Ty::Any)];

pub static BIT_SCAN1: Op = Op::function(
    "external_ntheory.bit_scan1",
    "sympy.external.ntheory.bit_scan1",
    X_N,
    Ty::Any,
    |ctx, a| scan1(&arg(ctx, a, 0)?, &arg(ctx, a, 1)?),
);

pub static BIT_SCAN0: Op = Op::function(
    "external_ntheory.bit_scan0",
    "sympy.external.ntheory.bit_scan0",
    X_N,
    Ty::Any,
    |ctx, a| {
        let (x, n) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        if n.is_negative() {
            return Err(negative_shift());
        }
        let Some(shift) = n.to_u64() else {
            return Err(value_error("shift count is too large"));
        };
        scan1(&(x + (BigInt::one() << shift)), &n)
    },
);

pub static REMOVE: Op = Op::function(
    "external_ntheory.remove",
    "sympy.external.ntheory.remove",
    &[pos("x", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (x, f) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        if f < BigInt::from(2) {
            return Err(value_error("factor must be > 1"));
        }
        if x.is_zero() {
            return Ok(Value::Tuple(vec![Value::int(0), Value::int(0)]));
        }
        let (y, m) = util::remove(&x, &f);
        Ok(pair(y, BigInt::from(m)))
    },
);

pub static FACTORIAL: Op = Op::function(
    "external_ntheory.factorial",
    "sympy.external.ntheory.factorial",
    X,
    Ty::Any,
    |ctx, a| {
        let x = int_arg(ctx, a, 0)?;
        let Some(n) = x.to_u64() else {
            return Err(value_error("factorial() of a negative or too large number"));
        };
        let mut p = BigInt::one();
        for k in 2..=n {
            p *= k;
        }
        Ok(int_val(p))
    },
);

/// `mlib.isqrt`/`mlib.sqrtrem` of a negative number go through a complex
/// power, which `int()` then rejects.
fn nonnegative(x: &BigInt) -> Result<()> {
    if x.is_negative() {
        return Err(type_error(
            "int() argument must be a string, a bytes-like object or a real number, not 'complex'",
        ));
    }
    Ok(())
}

pub static SQRT: Op = Op::function(
    "external_ntheory.sqrt",
    "sympy.external.ntheory.sqrt",
    X,
    Ty::Any,
    |ctx, a| {
        let x = int_arg(ctx, a, 0)?;
        nonnegative(&x)?;
        Ok(int_val(util::isqrt(&x)))
    },
);

pub static SQRTREM: Op = Op::function(
    "external_ntheory.sqrtrem",
    "sympy.external.ntheory.sqrtrem",
    X,
    Ty::Any,
    |ctx, a| {
        let x = int_arg(ctx, a, 0)?;
        nonnegative(&x)?;
        let (s, r) = util::sqrtrem(&x);
        Ok(pair(s, r))
    },
);

pub static GCDEXT: Op = Op::function(
    "external_ntheory.gcdext",
    "sympy.external.ntheory.gcdext",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (g, x, y) = util::gcdext(&arg(ctx, a, 0)?, &arg(ctx, a, 1)?);
        Ok(Value::Tuple(vec![int_val(g), int_val(x), int_val(y)]))
    },
);

pub static IS_SQUARE: Op = Op::function(
    "external_ntheory.is_square",
    "sympy.external.ntheory.is_square",
    X,
    Ty::Any,
    |ctx, a| Ok(Value::Bool(pt::is_square(&arg(ctx, a, 0)?))),
);

pub static INVERT: Op = Op::function(
    "external_ntheory.invert",
    "sympy.external.ntheory.invert",
    &[pos("x", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (x, m) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        let none = || zero_division("invert() no inverse exists");
        if m.is_zero() {
            return Err(none());
        }
        let r = util::invert(&x, &m).ok_or_else(none)?;
        // Python's `pow(x, -1, m)` has the sign of `m`.
        Ok(int_val(if m.is_negative() && !r.is_zero() {
            r + m
        } else {
            r
        }))
    },
);

fn odd_positive(y: &BigInt, what: &str) -> Result<()> {
    if !y.is_positive() || y.is_even() {
        return Err(value_error(format!("y should be an odd {what}")));
    }
    Ok(())
}

fn jacobi(x: &BigInt, y: &BigInt) -> Result<i32> {
    odd_positive(y, "positive integer")?;
    Ok(pt::jacobi(x, y))
}

pub static LEGENDRE: Op = Op::function(
    "external_ntheory.legendre",
    "sympy.external.ntheory.legendre",
    X_Y,
    Ty::Any,
    |ctx, a| {
        let (x, y) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        odd_positive(&y, "prime")?;
        let x = x.mod_floor(&y);
        if x.is_zero() {
            return Ok(Value::int(0));
        }
        let e: BigInt = (&y - 1) / 2;
        let one = x.modpow(&e, &y).is_one();
        Ok(Value::int(if one { 1 } else { -1 }))
    },
);

pub static JACOBI: Op = Op::function(
    "external_ntheory.jacobi",
    "sympy.external.ntheory.jacobi",
    X_Y,
    Ty::Any,
    |ctx, a| {
        let j = jacobi(&arg(ctx, a, 0)?, &arg(ctx, a, 1)?)?;
        Ok(Value::int(i64::from(j)))
    },
);

pub static KRONECKER: Op = Op::function(
    "external_ntheory.kronecker",
    "sympy.external.ntheory.kronecker",
    X_Y,
    Ty::Any,
    |ctx, a| {
        let (x, y) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        if !x.gcd(&y).is_one() {
            return Ok(Value::int(0));
        }
        if y.is_zero() {
            return Ok(Value::int(1));
        }
        let mut sign = if y.is_negative() && x.is_negative() {
            -1
        } else {
            1
        };
        let y = y.abs();
        let s = util::bit_scan1(&y);
        let y: BigInt = y >> s;
        let r = x.mod_floor(&BigInt::from(8)).to_u32().unwrap_or(0);
        if s % 2 == 1 && (r == 3 || r == 5) {
            sign = -sign;
        }
        Ok(Value::int(i64::from(sign * jacobi(&x, &y)?)))
    },
);

pub static IROOT: Op = Op::function(
    "external_ntheory.iroot",
    "sympy.external.ntheory.iroot",
    &[pos("y", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (y, n) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        if y.is_negative() {
            return Err(value_error("y must be nonnegative"));
        }
        if !n.is_positive() {
            return Err(value_error("n must be positive"));
        }
        if y.is_zero() || y.is_one() {
            return Ok(Value::Tuple(vec![int_val(y), Value::Bool(true)]));
        }
        let Some(k) = n.to_u32() else {
            return Ok(Value::Tuple(vec![Value::int(1), Value::Bool(false)]));
        };
        let (r, exact) = util::iroot(&y, k);
        Ok(Value::Tuple(vec![int_val(r), Value::Bool(exact)]))
    },
);

/// The checks shared by the probable-prime tests: the answer for `n`
/// below 1 (an error naming `name`), 1 and the even numbers, or None for
/// an odd `n > 1`.
fn trivial(n: &BigInt, name: &str) -> Result<Option<bool>> {
    if !n.is_positive() {
        return Err(value_error(format!(
            "{name}() requires 'n' be greater than 0"
        )));
    }
    if n.is_one() {
        return Ok(Some(false));
    }
    if n.is_even() {
        return Ok(Some(*n == BigInt::from(2)));
    }
    Ok(None)
}

pub static IS_FERMAT_PRP: Op = Op::function(
    "external_ntheory.is_fermat_prp",
    "sympy.external.ntheory.is_fermat_prp",
    N_A,
    Ty::Any,
    |ctx, a| {
        pt::is_fermat_prp(&arg(ctx, a, 0)?, &arg(ctx, a, 1)?)
            .map(Value::Bool)
            .map_err(value_error)
    },
);

pub static IS_EULER_PRP: Op = Op::function(
    "external_ntheory.is_euler_prp",
    "sympy.external.ntheory.is_euler_prp",
    N_A,
    Ty::Any,
    |ctx, a| {
        pt::is_euler_prp(&arg(ctx, a, 0)?, &arg(ctx, a, 1)?)
            .map(Value::Bool)
            .map_err(value_error)
    },
);

pub static IS_STRONG_PRP: Op = Op::function(
    "external_ntheory.is_strong_prp",
    "sympy.external.ntheory.is_strong_prp",
    N_A,
    Ty::Any,
    |ctx, a| {
        let (n, b) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?);
        if b < BigInt::from(2) {
            return Err(value_error(
                "is_strong_prp() requires 'a' greater than or equal to 2",
            ));
        }
        if let Some(r) = trivial(&n, "is_strong_prp")? {
            return Ok(Value::Bool(r));
        }
        let b = b.mod_floor(&n);
        if !n.gcd(&b).is_one() {
            return Err(value_error("is_strong_prp() requires gcd(n,a) == 1"));
        }
        Ok(Value::Bool(pt::is_strong_prp_raw(&n, &b)))
    },
);

pub static IS_FIBONACCI_PRP: Op = Op::function(
    "external_ntheory.is_fibonacci_prp",
    "sympy.external.ntheory.is_fibonacci_prp",
    N_P_Q,
    Ty::Any,
    |ctx, a| {
        let (n, p, q) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?, arg(ctx, a, 2)?);
        let d: BigInt = &p * &p - 4 * &q;
        if d.is_zero() || !p.is_positive() || !q.abs().is_one() {
            return Err(value_error("invalid values for p,q in is_fibonacci_prp()"));
        }
        if let Some(r) = trivial(&n, "is_fibonacci_prp")? {
            return Ok(Value::Bool(r));
        }
        let v = pt::lucas_sequence(&n, &p, &q, &n).1;
        Ok(Value::Bool(v == p.mod_floor(&n)))
    },
);

/// The validation `is_lucas_prp` and `is_strong_lucas_prp` share: the
/// discriminant, or the trivial answer.
fn lucas_setup(
    n: &BigInt,
    p: &BigInt,
    q: &BigInt,
    name: &str,
    n_name: &str,
) -> Result<std::result::Result<BigInt, bool>> {
    let d: BigInt = p * p - 4 * q;
    if d.is_zero() {
        return Err(value_error(format!("invalid values for p,q in {name}()")));
    }
    if let Some(r) = trivial(n, n_name)? {
        return Ok(Err(r));
    }
    let g = n.gcd(&(q * &d));
    if !g.is_one() && g != *n {
        return Err(value_error(format!("{name}() requires gcd(n,2*q*D) == 1")));
    }
    Ok(Ok(d))
}

pub static IS_LUCAS_PRP: Op = Op::function(
    "external_ntheory.is_lucas_prp",
    "sympy.external.ntheory.is_lucas_prp",
    N_P_Q,
    Ty::Any,
    |ctx, a| {
        let (n, p, q) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?, arg(ctx, a, 2)?);
        let d = match lucas_setup(&n, &p, &q, "is_lucas_prp", "is_lucas_prp")? {
            Ok(d) => d,
            Err(r) => return Ok(Value::Bool(r)),
        };
        let k = &n - BigInt::from(pt::jacobi(&d, &n));
        Ok(Value::Bool(pt::lucas_sequence(&n, &p, &q, &k).0.is_zero()))
    },
);

pub static IS_STRONG_LUCAS_PRP: Op = Op::function(
    "external_ntheory.is_strong_lucas_prp",
    "sympy.external.ntheory.is_strong_lucas_prp",
    N_P_Q,
    Ty::Any,
    |ctx, a| {
        let (n, p, q) = (arg(ctx, a, 0)?, arg(ctx, a, 1)?, arg(ctx, a, 2)?);
        // SymPy's message for `n < 1` here names `is_selfridge_prp`.
        let d = match lucas_setup(&n, &p, &q, "is_strong_lucas_prp", "is_selfridge_prp")? {
            Ok(d) => d,
            Err(r) => return Ok(Value::Bool(r)),
        };
        let m = &n - BigInt::from(pt::jacobi(&d, &n));
        let s = util::bit_scan1(&m);
        let (u, mut v, mut qk) = pt::lucas_sequence(&n, &p, &q, &(&m >> s));
        if u.is_zero() || v.is_zero() {
            return Ok(Value::Bool(true));
        }
        for _ in 1..s {
            v = (&v * &v - BigInt::from(2) * &qk).mod_floor(&n);
            if v.is_zero() {
                return Ok(Value::Bool(true));
            }
            qk = (&qk * &qk).mod_floor(&n);
        }
        Ok(Value::Bool(false))
    },
);

pub static IS_SELFRIDGE_PRP: Op = Op::function(
    "external_ntheory.is_selfridge_prp",
    "sympy.external.ntheory.is_selfridge_prp",
    N,
    Ty::Any,
    |ctx, a| {
        pt::is_selfridge_prp(&arg(ctx, a, 0)?)
            .map(Value::Bool)
            .map_err(value_error)
    },
);

pub static IS_STRONG_SELFRIDGE_PRP: Op = Op::function(
    "external_ntheory.is_strong_selfridge_prp",
    "sympy.external.ntheory.is_strong_selfridge_prp",
    N,
    Ty::Any,
    |ctx, a| {
        pt::is_strong_selfridge_prp(&arg(ctx, a, 0)?)
            .map(Value::Bool)
            .map_err(value_error)
    },
);

pub static IS_BPSW_PRP: Op = Op::function(
    "external_ntheory.is_bpsw_prp",
    "sympy.external.ntheory.is_bpsw_prp",
    N,
    Ty::Any,
    |ctx, a| {
        let n = arg(ctx, a, 0)?;
        if let Some(r) = trivial(&n, "is_bpsw_prp")? {
            return Ok(Value::Bool(r));
        }
        Ok(Value::Bool(
            pt::is_strong_prp_raw(&n, &BigInt::from(2))
                && pt::is_selfridge_prp(&n).map_err(value_error)?,
        ))
    },
);

pub static IS_STRONG_BPSW_PRP: Op = Op::function(
    "external_ntheory.is_strong_bpsw_prp",
    "sympy.external.ntheory.is_strong_bpsw_prp",
    N,
    Ty::Any,
    |ctx, a| {
        let n = arg(ctx, a, 0)?;
        if let Some(r) = trivial(&n, "is_strong_bpsw_prp")? {
            return Ok(Value::Bool(r));
        }
        Ok(Value::Bool(
            pt::is_strong_prp_raw(&n, &BigInt::from(2))
                && pt::is_strong_selfridge_prp(&n).map_err(value_error)?,
        ))
    },
);

fn decimal_value(c: char) -> Option<u32> {
    const ZEROS: &[u32] = &[
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
        0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
        0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
        0x114D0, 0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50,
        0x11D50, 0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1E140,
        0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
    ];
    let u = c as u32;
    // The mathematical digits: five runs of ten.
    if (0x1D7CE..=0x1D7FF).contains(&u) {
        return Some((u - 0x1D7CE) % 10);
    }
    ZEROS
        .iter()
        .find(|&&z| (z..z + 10).contains(&u))
        .map(|&z| u - z)
}

/// `version_tuple(vstring)`: the digit runs (as ints) and lowercase
/// letter runs of a version string, with every other character run kept
/// as text and the dots dropped.
pub static VERSION_TUPLE: Op = Op::function(
    "version_tuple",
    "sympy.external.importtools.version_tuple",
    &[pos("vstring", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        let Some(s) = str_of(ctx, &v) else {
            return Err(type_error(format!(
                "expected string or bytes-like object, got '{}'",
                ctx.host.type_name(&v)
            )));
        };
        #[derive(PartialEq, Clone, Copy)]
        enum Kind {
            Digit,
            Lower,
            Dot,
            Other,
        }
        let kind = |c: char| {
            if decimal_value(c).is_some() {
                Kind::Digit
            } else if c.is_ascii_lowercase() {
                Kind::Lower
            } else if c == '.' {
                Kind::Dot
            } else {
                Kind::Other
            }
        };
        let mut out = Vec::new();
        let mut push = |run: &str, k: Kind| match k {
            Kind::Dot => {}
            Kind::Digit => out.push(
                match run
                    .chars()
                    .map(|c| char::from_digit(decimal_value(c).unwrap(), 10).unwrap())
                    .collect::<String>()
                    .parse::<BigInt>()
                {
                    Ok(n) => int_val(n),
                    Err(_) => Value::str(run),
                },
            ),
            _ => out.push(Value::str(run)),
        };
        let mut run = String::new();
        let mut current = Kind::Other;
        for c in s.chars() {
            let k = kind(c);
            // A dot is a token of its own; the other kinds extend a run.
            if !run.is_empty() && (k != current || k == Kind::Dot) {
                push(&run, current);
                run.clear();
            }
            current = k;
            run.push(c);
        }
        if !run.is_empty() {
            push(&run, current);
        }
        Ok(Value::Tuple(out))
    },
);

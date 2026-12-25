//! `sympy.polys.galoistools`: dense polynomials over `GF(p)` given as
//! lists of Python ints (`bela_polys::galoistools`). (`gf_int`,
//! `gf_trunc`, `gf_from_int_poly` and
//! `gf_to_int_poly`, whose behaviour is Python's object protocols, stay in
//! the Python adapter.)

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::galoistools::{self as gf, Gf, GfFactorMethod};
use bela_polys::gfsolve;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{FromPrimitive, ToPrimitive, Zero};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;
use bela_native_polys::dfn;
use bela_native_polys::ops::polys::{dense, domains, elements};
use dense::basic::items;

fn big(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        v => Ok(ctx.host.int(v)?.to_big()),
    }
}

/// The modulus: a positive machine word.
fn modulus(ctx: &Ctx<'_>, p: &Value) -> Result<u64> {
    if let Value::Int(i) = p
        && let Some(w) = i.to_i64()
        && w > 0
    {
        return Ok(w as u64);
    }
    let p = big(ctx, p)?;
    if p.is_zero() {
        // SymPy's `% p` of the coefficients.
        return Err(NativeError::Core(Error::ZeroDivision(
            "integer modulo by zero".into(),
        )));
    }
    p.to_u64()
        .filter(|&p| p > 0)
        .ok_or_else(|| NativeError::Core(Error::Overflow(format!("modulus {p} is not supported"))))
}

/// The items of a list or tuple (borrowed), or of a host iterable.
fn seq<'a>(ctx: &Ctx<'_>, f: &'a Value) -> Result<std::borrow::Cow<'a, [Value]>> {
    match f {
        Value::List(xs) | Value::Tuple(xs) => Ok(std::borrow::Cow::Borrowed(xs)),
        f => ctx
            .host
            .iter_items(f, false)?
            .map(std::borrow::Cow::Owned)
            .ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(f)
                )))
            }),
    }
}

fn ints(ctx: &Ctx<'_>, f: &Value) -> Result<Vec<BigInt>> {
    seq(ctx, f)?.iter().map(|c| big(ctx, c)).collect()
}

fn residue(ctx: &Ctx<'_>, c: &Value, p: u64) -> Result<u64> {
    if let Value::Int(i) = c
        && let Some(w) = i.to_i64()
    {
        return Ok((i128::from(w).rem_euclid(i128::from(p))) as u64);
    }
    Ok(big(ctx, c)?.mod_floor(&BigInt::from(p)).to_u64().unwrap())
}

/// A list of ints reduced modulo `p`.
fn gf_in(ctx: &Ctx<'_>, f: &Value, p: u64) -> Result<Gf> {
    seq(ctx, f)?.iter().map(|c| residue(ctx, c, p)).collect()
}

fn gfs_in(ctx: &Ctx<'_>, f: &Value, p: u64) -> Result<Vec<Gf>> {
    seq(ctx, f)?.iter().map(|g| gf_in(ctx, g, p)).collect()
}

fn usize_of(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<usize> {
    dense::usize_arg(ctx, v, name)
}

fn kzero(ctx: &Ctx<'_>, k: &Value) -> Result<Value> {
    let k = domains::dom(ctx, k)?;
    Ok(Value::element(&k, k.zero()))
}

fn from_dict(ctx: &Ctx<'_>, f: &Value, p: u64) -> Result<Gf> {
    let Some(crate::context::Items::Mapping(kv)) = ctx.items(f)? else {
        return Err(NativeError::Core(Error::Type(format!(
            "'{}' object is not a mapping",
            ctx.host.type_name(f)
        ))));
    };
    let mut terms = vec![];
    for (k, v) in kv {
        let k = match &k {
            Value::Tuple(xs) | Value::List(xs) if !xs.is_empty() => usize_of(ctx, &xs[0], "k")?,
            k => usize_of(ctx, k, "k")?,
        };
        terms.push((k, big(ctx, &v)?));
    }
    Ok(gf::gf_from_dict(&terms, p))
}

fn expand(ctx: &Ctx<'_>, ff: &Value, p: u64) -> Result<Gf> {
    let (lc, fs) = match ff {
        Value::Tuple(t) if t.len() == 2 => (residue(ctx, &t[0], p)?, t[1].clone()),
        _ => (1, ff.clone()),
    };
    let mut items = vec![];
    for item in seq(ctx, &fs)?.iter() {
        let pair = seq(ctx, item)?;
        if pair.len() != 2 {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "too many values to unpack (expected 2, got {})",
                pair.len()
            ))));
        }
        items.push((gf_in(ctx, &pair[0], p)?, usize_of(ctx, &pair[1], "k")?));
    }
    Ok(gf::gf_expand(lc, &items, p))
}

fn factor_method(ctx: &Ctx<'_>, m: Option<Value>) -> Result<GfFactorMethod> {
    match m {
        Some(m) => {
            let m = ctx.string(&m, "method")?;
            GfFactorMethod::from_name(&m).ok_or_else(|| NativeError::Core(Error::Key(m)))
        }
        None => GfFactorMethod::configured().map_err(dense::perr),
    }
}

/// `gf_to_dict(f, p, symmetric)`: SymPy's loop over the coefficients as
/// given (`gf_int(a, p)` maps `a > p // 2` to `a - p` without reducing
/// `a`; `symmetric=False` keeps them).
fn to_dict(ctx: &Ctx<'_>, f: &Value, p: &Value, sym: bool) -> Result<Value> {
    // Machine-word coefficients and modulus: no big integers.
    if let (Value::List(xs) | Value::Tuple(xs), Value::Int(pi)) = (f, p)
        && let Some(pw) = pi.to_i64()
    {
        let words: Option<Vec<i64>> = xs
            .iter()
            .map(|c| match c {
                Value::Int(i) => i.to_i64(),
                _ => None,
            })
            .collect();
        if let Some(words) = words {
            let half = pw.div_euclid(2);
            let n = words.len();
            let mut out = Vec::with_capacity(n);
            for k in 0..n {
                let a = words[n - 1 - k];
                let a = if sym && a > half {
                    i128::from(a) - i128::from(pw)
                } else {
                    i128::from(a)
                };
                if a != 0 {
                    let v = match i64::try_from(a) {
                        Ok(w) => Value::int(w),
                        Err(_) => Value::Int(BigInt::from(a).into()),
                    };
                    out.push((Value::int(k as i64), v));
                }
            }
            return Ok(Value::Dict(out));
        }
    }
    let f = ints(ctx, f)?;
    let p = big(ctx, p)?;
    let half = p.div_floor(&BigInt::from(2));
    let n = f.len();
    let mut out = vec![];
    for k in 0..n {
        let a = &f[n - 1 - k];
        let a = if sym && *a > half { a - &p } else { a.clone() };
        if !a.is_zero() {
            out.push((Value::int(k as i64), Value::Int(a.into())));
        }
    }
    Ok(Value::Dict(out))
}

fn rshift(ctx: &Ctx<'_>, f: &Value, n: &Value) -> Result<Value> {
    let n = usize_of(ctx, n, "n")?;
    let v = items(ctx, f)?.to_vec();
    if n == 0 {
        return Ok(Value::Tuple(vec![f.clone(), Value::List(vec![])]));
    }
    let k = v.len().saturating_sub(n);
    Ok(Value::Tuple(vec![
        Value::List(v[..k].to_vec()),
        Value::List(v[k..].to_vec()),
    ]))
}

fn lshift(ctx: &Ctx<'_>, f: &Value, n: &Value, k: &Value) -> Result<Value> {
    // Repeating the zero coefficients a nonpositive number of times adds none.
    let n = ctx.index(n, "n")?.max(0) as usize;
    let mut v = items(ctx, f)?.to_vec();
    if v.is_empty() {
        return Ok(f.clone());
    }
    let z = kzero(ctx, k)?;
    v.extend(std::iter::repeat_n(z, n));
    Ok(Value::List(v))
}

fn sqf_list(ctx: &Ctx<'_>, f: &Value, p: &Value, all: bool) -> Result<(u64, Vec<(Gf, usize)>)> {
    if all {
        return Err(NativeError::Core(Error::InvalidArgument(
            "'all=True' is not supported yet".into(),
        )));
    }
    let p = modulus(ctx, p)?;
    gf::gf_sqf_list(&gf_in(ctx, f, p)?, p).map_err(dense::perr)
}

macro_rules! unary {
    ($($stat:ident $name:ident),*) => {$(
        dfn!($stat, "galoistools", ctx, $name(f: obj, p: obj, K: obj) => {
            let p = modulus(ctx, &p)?;
            gf::$name(&gf_in(ctx, &f, p)?, p)
        });
    )*};
}

macro_rules! binary {
    ($($stat:ident $name:ident),*) => {$(
        dfn!($stat, "galoistools", ctx, $name(f: obj, g: obj, p: obj, K: obj) => {
            let p = modulus(ctx, &p)?;
            gf::$name(&gf_in(ctx, &f, p)?, &gf_in(ctx, &g, p)?, p)
        });
    )*};
}

macro_rules! ground {
    ($($stat:ident $name:ident),*) => {$(
        dfn!($stat, "galoistools", ctx, $name(f: obj, a: obj, p: obj, K: obj) => {
            let p = modulus(ctx, &p)?;
            gf::$name(&gf_in(ctx, &f, p)?, residue(ctx, &a, p)?, p)
        });
    )*};
}

macro_rules! ternary {
    ($($stat:ident $name:ident),*) => {$(
        dfn!($stat, "galoistools", ctx, $name(f: obj, g: obj, h: obj, p: obj, K: obj) => {
            let p = modulus(ctx, &p)?;
            gf::$name(&gf_in(ctx, &f, p)?, &gf_in(ctx, &g, p)?, &gf_in(ctx, &h, p)?, p)
        });
    )*};
}

dfn!(GF_CRT, "galoistools", ctx, gf_crt(U: obj, M: obj, K: opt = None) => gf::gf_crt(&ints(ctx, &U)?, &ints(ctx, &M)?));
dfn!(GF_CRT1, "galoistools", ctx, gf_crt1(M: obj, K: obj) => gf::gf_crt1(&ints(ctx, &M)?));
dfn!(GF_CRT2, "galoistools", ctx, gf_crt2(U: obj, M: obj, p: obj, E: obj, S: obj, K: obj) => gf::gf_crt2(&ints(ctx, &U)?, &ints(ctx, &M)?, &big(ctx, &p)?, &ints(ctx, &E)?, &ints(ctx, &S)?));
dfn!(GF_NORMAL, "galoistools", ctx, gf_normal(f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_strip(gf_in(ctx, &f, p)?)
});
dfn!(GF_FROM_DICT, "galoistools", ctx, gf_from_dict(f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    from_dict(ctx, &f, p)
});
dfn!(GF_TO_DICT, "galoistools", ctx, gf_to_dict(f: obj, p: obj, symmetric: bool = true) => to_dict(ctx, &f, &p, symmetric); fast GfToDict);
dfn!(GF_NEG, "galoistools", ctx, gf_neg(f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_neg(&gf_in(ctx, &f, p)?, p)
});
pub static GF_ADD_GROUND: crate::Op = crate::Op::function(
    "gf_add_ground",
    "sympy.polys.galoistools.gf_add_ground",
    &[
        crate::op::pos("f", crate::Ty::Any),
        crate::op::pos("a", crate::Ty::Any),
        crate::op::pos("p", crate::Ty::Any),
        crate::op::pos("K", crate::Ty::Any),
    ],
    crate::Ty::Any,
    add_ground_raw,
)
.borrow_objects();
fn add_ground_raw(ctx: &Ctx<'_>, args: &crate::Args) -> Result<Value> {
    use crate::object::slot;
    let f = args.value(0);
    let a = args.value(1);
    let p = args.value(2);
    let a = if !ctx.truthy(&f)? {
        crate::raw_ops::remainder(ctx, &a, &p)?
    } else {
        let last = slot::get_item(ctx, &f, &Value::int(-1))?;
        let sum = elements::operators::binary(ctx, crate::Arith::Add, &last, &a)?;
        let a = crate::raw_ops::remainder(ctx, &sum, &p)?;
        if ctx.host.len_object(&f)? > 1 {
            let prefix = slot::get_item(
                ctx,
                &f,
                &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                    start: Value::None,
                    stop: Value::int(-1),
                    step: Value::None,
                    original: None,
                })),
            )?;
            return crate::raw_ops::binary(ctx, crate::Arith::Add, &prefix, &Value::List(vec![a]));
        }
        a
    };
    Ok(Value::List(if ctx.truthy(&a)? { vec![a] } else { vec![] }))
}
ground!(GF_MUL_GROUND gf_mul_ground);
dfn!(GF_SUB_GROUND, "galoistools", ctx, gf_sub_ground(f: obj, a: obj, p: obj, K: obj) => {
    use dense::IntoVal;
    let p = modulus(ctx, &p)?;
    let source = seq(ctx, &f)?;
    let coeffs = source.iter().map(|c| residue(ctx, c, p)).collect::<Result<Vec<_>>>()?;
    let result = gf::gf_sub_ground(&coeffs, residue(ctx, &a, p)?, p);
    if ctx.host.exports_containers() && source.len() > 1 {
        // The compatibility helper changes only the last coefficient.
        let mut out = source.into_owned();
        *out.last_mut().expect("nonempty polynomial") = Value::int_u64(result[result.len() - 1]);
        Ok(Value::List(out))
    } else {
        result.val(ctx, None)
    }
});
binary!(GF_ADD gf_add, GF_SUB gf_sub, GF_MUL gf_mul, GF_COMPOSE gf_compose);
unary!(GF_SQR gf_sqr, GF_DIFF gf_diff, GF_SQF_PART gf_sqf_part, GF_IRRED_P_BEN_OR gf_irred_p_ben_or, GF_IRRED_P_RABIN gf_irred_p_rabin, GF_IRREDUCIBLE_P gf_irreducible_p, GF_SQF_P gf_sqf_p, GF_BERLEKAMP gf_berlekamp, GF_DDF_ZASSENHAUS gf_ddf_zassenhaus, GF_DDF_SHOUP gf_ddf_shoup, GF_SHOUP gf_shoup);
dfn!(GF_ZASSENHAUS, "galoistools", ctx, gf_zassenhaus(f: obj, p: obj, K: obj) => {
    use dense::IntoVal;
    let p = modulus(ctx, &p)?;
    let coeffs = gf_in(ctx, &f, p)?;
    let factors = gf::gf_zassenhaus(&coeffs, p).map_err(dense::perr)?;
    if ctx.host.exports_containers() && factors.as_slice() == [coeffs] {
        // An unsplit polynomial is passed through by the reference algorithm.
        Ok(Value::List(vec![f.into_owned()]))
    } else {
        factors.val(ctx, None)
    }
});
ternary!(GF_ADD_MUL gf_add_mul, GF_SUB_MUL gf_sub_mul);
dfn!(GF_FROBENIUS_MONOMIAL_BASE, "galoistools", ctx, gf_frobenius_monomial_base(g: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_frobenius_monomial_base(&gf_in(ctx, &g, p)?, p)
});
dfn!(GF_EXPAND, "galoistools", ctx, gf_expand(F: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    expand(ctx, &F, p)
});
dfn!(GF_LSHIFT, "galoistools", ctx, gf_lshift(f: obj, n: obj, K: obj) => lshift(ctx, &f, &n, &K));
dfn!(GF_RSHIFT, "galoistools", ctx, gf_rshift(f: obj, n: obj, K: obj) => rshift(ctx, &f, &n));
dfn!(GF_POW, "galoistools", ctx, gf_pow(f: obj, n: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_pow(&gf_in(ctx, &f, p)?, usize_of(ctx, &n, "n")?, p)
});
dfn!(GF_FROBENIUS_MAP, "galoistools", ctx, gf_frobenius_map(f: obj, g: obj, b: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_frobenius_map(&gf_in(ctx, &f, p)?, &gf_in(ctx, &g, p)?, &gfs_in(ctx, &b, p)?, p)
});
dfn!(GF_POW_MOD, "galoistools", ctx, gf_pow_mod(f: obj, n: obj, g: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    let n = big(ctx, &n)?;
    if n < BigInt::from(0) {
        return Err(NativeError::Core(Error::Overflow(
            "can't convert negative int to unsigned".into(),
        )));
    }
    gf::gf_pow_mod_big(&gf_in(ctx, &f, p)?, &n, &gf_in(ctx, &g, p)?, p)
});
dfn!(GF_EVAL, "galoistools", ctx, gf_eval(f: obj, a: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_eval(&gf_in(ctx, &f, p)?, residue(ctx, &a, p)?, p)
});
dfn!(GF_MULTI_EVAL, "galoistools", ctx, gf_multi_eval(f: obj, A: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_multi_eval(&gf_in(ctx, &f, p)?, &gf_in(ctx, &A, p)?, p)
});
dfn!(GF_COMPOSE_MOD, "galoistools", ctx, gf_compose_mod(g: obj, h: obj, f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_compose_mod(&gf_in(ctx, &g, p)?, &gf_in(ctx, &h, p)?, &gf_in(ctx, &f, p)?, p)
});
dfn!(GF_TRACE_MAP, "galoistools", ctx, gf_trace_map(a: obj, b: obj, c: obj, n: obj, f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_trace_map(&gf_in(ctx, &a, p)?, &gf_in(ctx, &b, p)?, &gf_in(ctx, &c, p)?, usize_of(ctx, &n, "n")?, &gf_in(ctx, &f, p)?, p)
});
dfn!(GF_RANDOM, "galoistools", ctx, gf_random(n: obj, p: obj, K: obj) => random_dense(ctx,&n,&p,&K,false));
dfn!(GF_IRREDUCIBLE, "galoistools", ctx, gf_irreducible(n: obj, p: obj, K: obj) => random_dense(ctx,&n,&p,&K,true));

fn random_dense(
    ctx: &Ctx<'_>,
    n: &Value,
    p: &Value,
    k: &Value,
    irreducible: bool,
) -> Result<Value> {
    let degree = match n {
        Value::Int(n) => n.to_big(),
        _ => ctx.host.index_integer(n)?.to_big(),
    };
    let degree = if degree.sign() == num_bigint::Sign::Minus {
        0
    } else {
        degree.to_usize().ok_or(NativeError::Memory)?
    };
    let prime = big(ctx, p)?;
    let high = prime
        .to_f64()
        .filter(|f| f.is_finite())
        .ok_or_else(|| Error::Overflow("int too large to convert to float".into()))?;
    let domain = ctx
        .domain(k)?
        .ok_or_else(|| Error::Type("expected a polynomial domain".into()))?;
    let modulus = if irreducible {
        Some(modulus(ctx, p)?)
    } else {
        None
    };
    let mut rng = bela_native_ntheory_support::primitive_source::typed(
        ctx.host.random_source(&Value::Builtin("_sympy_random"))?,
    );
    loop {
        let mut coefficients = Vec::new();
        coefficients
            .try_reserve_exact(degree.checked_add(1).ok_or(NativeError::Memory)?)
            .map_err(|_| NativeError::Memory)?;
        coefficients.push(BigInt::from(1));
        for _ in 0..degree {
            let draw = rng.uniform(0.0, high)?;
            coefficients.push(BigInt::from_f64(draw).ok_or_else(|| {
                Error::Overflow("cannot convert float infinity to integer".into())
            })?);
        }
        if let Some(p) = modulus {
            let f = coefficients
                .iter()
                .map(|c| {
                    c.mod_floor(&BigInt::from(p))
                        .to_u64()
                        .expect("reduced residue")
                })
                .collect::<Vec<_>>();
            if !gf::gf_irreducible_p(&f, p).map_err(dense::perr)? {
                continue;
            }
        }
        return Ok(Value::List(
            coefficients
                .into_iter()
                .map(|c| {
                    Ok(if matches!(domain, bela_polys::domain::Dom::ZZ) {
                        Value::Int(c.into())
                    } else {
                        Value::element(&domain, domain.from_int(c))
                    })
                })
                .collect::<Result<Vec<_>>>()?,
        ));
    }
}
dfn!(GF_SQF_LIST, "galoistools", ctx, gf_sqf_list(f: obj, p: obj, K: obj, all: bool = false) => sqf_list(ctx, &f, &p, all));
dfn!(GF_QMATRIX, "galoistools", ctx, gf_Qmatrix(f: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_qmatrix(&gf_in(ctx, &f, p)?, p)
});
dfn!(GF_QBASIS, "galoistools", ctx, gf_Qbasis(Q: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_qbasis(&gfs_in(ctx, &Q, p)?, p)
});
dfn!(GF_EDF_ZASSENHAUS, "galoistools", ctx, gf_edf_zassenhaus(f: obj, n: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_edf_zassenhaus(&gf_in(ctx, &f, p)?, usize_of(ctx, &n, "n")?, p)
});
dfn!(GF_EDF_SHOUP, "galoistools", ctx, gf_edf_shoup(f: obj, n: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_edf_shoup(&gf_in(ctx, &f, p)?, usize_of(ctx, &n, "n")?, p)
});
dfn!(GF_FACTOR_SQF, "galoistools", ctx, gf_factor_sqf(f: obj, p: obj, K: obj, method: opt = None) => {
    use dense::IntoVal;
    let p = modulus(ctx, &p)?;
    let source = seq(ctx, &f)?;
    let coeffs = source.iter().map(|c| residue(ctx, c, p)).collect::<Result<Vec<_>>>()?;
    let (lc, factors) = gf::gf_factor_sqf(&coeffs, p, factor_method(ctx, method)?).map_err(dense::perr)?;
    let lc = if ctx.host.exports_containers() {
        source.first().cloned().unwrap_or_else(|| Value::int_u64(lc))
    } else {
        Value::int_u64(lc)
    };
    Ok::<_, NativeError>(Value::Tuple(vec![lc, factors.val(ctx, None)?]))
});
dfn!(GF_VALUE, "galoistools", ctx, gf_value(f: obj, a: obj) => gf::gf_value(&ints(ctx, &f)?, &big(ctx, &a)?));
dfn!(LINEAR_CONGRUENCE, "galoistools", ctx, linear_congruence(a: obj, b: obj, m: obj) => {
    let m = big(ctx, &m)?;
    // `a % m` (was a panic in the residue arithmetic).
    if m.is_zero() {
        return Err(Error::ZeroDivision("integer modulo by zero".into()).into());
    }
    gfsolve::linear_congruence(&big(ctx, &a)?, &big(ctx, &b)?, &m)
});
dfn!(CSOLVE_PRIME, "galoistools", ctx, csolve_prime(f: obj, p: obj, e: obj = 1) => {
    let e = usize_of(ctx, &e, "e")?;
    gfsolve::csolve_prime(&ints(ctx, &f)?, modulus(ctx, &p)?, e as u32)
});
dfn!(GF_CSOLVE, "galoistools", ctx, gf_csolve(f: obj, n: obj) => gfsolve::gf_csolve(&ints(ctx, &f)?, modulus(ctx, &n)?));
dfn!(CSOLVE_PRIME_LAS_VEGAS, "galoistools", ctx, _csolve_prime_las_vegas(f: obj, p: obj, seed: opt = None) => {
    let p = modulus(ctx, &p)?;
    gfsolve::csolve_prime_las_vegas(&gf_in(ctx, &f, p)?, p)
});
dfn!(GF_EXQUO, "galoistools", ctx, gf_exquo(f: obj, g: obj, p: obj, K: obj) => {
    let p = modulus(ctx, &p)?;
    gf::gf_exquo(&gf_in(ctx, &f, p)?, &gf_in(ctx, &g, p)?, p).map_err(|e| match e {
        // SymPy's `ExactQuotientFailed(f, g)` of the lists as given.
        bela_polys::domain::PolyError::ExactQuotientFailed => {
            let (f, g) = (f.clone().into_owned(), g.clone().into_owned());
            dense::exact_quotient_failed(ctx, f, g, None).unwrap_or_else(|e| e)
        }
        e => dense::perr(e),
    })
});

/// Whether the modulus is zero (SymPy's division-based functions then
/// fail at `K.invert(a, 0)`, see [`zero`]).
fn zero_modulus(ctx: &Ctx<'_>, p: &Value) -> Result<bool> {
    Ok(match p {
        Value::Int(i) => i.is_zero(),
        v => big(ctx, v)?.is_zero(),
    })
}

/// SymPy's division-based `galoistools` functions over `p = 0`, on the
/// lists as given (nothing is reduced `% p` before an inversion):
/// `ZZ.invert(a, 0)` is `gcdex(a, 0)`'s `s % 0` (`ZeroDivisionError`)
/// for `a = ±1`, else `NotInvertible("zero divisor")`.
mod zero {
    use super::*;

    fn division_by_zero() -> NativeError {
        NativeError::Core(Error::ZeroDivision("integer modulo by zero".into()))
    }

    pub fn invert(a: &BigInt) -> NativeError {
        if a.magnitude() == &num_bigint::BigUint::from(1u32) {
            return division_by_zero();
        }
        NativeError::Core(Error::Polynomial("NotInvertible: zero divisor".into()))
    }

    fn no_division() -> NativeError {
        NativeError::Core(Error::ZeroDivision("polynomial division".into()))
    }

    pub fn list(v: Vec<BigInt>) -> Value {
        Value::List(
            v.into_iter()
                .map(|c| Value::Int(bela_core::Integer::from_big(c)))
                .collect(),
        )
    }

    /// `gf_div(f, g, 0)`.
    pub fn div(f: &[BigInt], g: &[BigInt]) -> Result<(Vec<BigInt>, Vec<BigInt>)> {
        if g.is_empty() {
            return Err(no_division());
        }
        if f.len() < g.len() {
            return Ok((vec![], f.to_vec()));
        }
        Err(invert(&g[0]))
    }

    /// `gf_quo(f, g, 0)`.
    pub fn quo(f: &[BigInt], g: &[BigInt]) -> Result<Vec<BigInt>> {
        div(f, g).map(|(q, _)| q)
    }

    /// `gf_monic(f, 0)`.
    pub fn monic(f: &[BigInt]) -> Result<(BigInt, Vec<BigInt>)> {
        match f.first() {
            None => Ok((BigInt::zero(), vec![])),
            Some(lc) if *lc == BigInt::from(1) => Ok((lc.clone(), f.to_vec())),
            Some(lc) => Err(invert(lc)),
        }
    }

    /// `gf_gcd(f, g, 0)`.
    pub fn gcd(f: &[BigInt], g: &[BigInt]) -> Result<Vec<BigInt>> {
        let (mut f, mut g) = (f.to_vec(), g.to_vec());
        while !g.is_empty() {
            let r = div(&f, &g)?.1;
            f = std::mem::replace(&mut g, r);
        }
        Ok(monic(&f)?.1)
    }

    /// `gf_lcm(f, g, 0)`: `[]` for a zero argument, else `gf_mul`'s `% 0`.
    pub fn lcm(f: &[BigInt], g: &[BigInt]) -> Result<Vec<BigInt>> {
        if f.is_empty() || g.is_empty() {
            return Ok(vec![]);
        }
        Err(division_by_zero())
    }

    /// `gf_cofactors(f, g, 0)`.
    pub fn cofactors(f: &[BigInt], g: &[BigInt]) -> Result<Value> {
        if f.is_empty() && g.is_empty() {
            return Ok(Value::Tuple(vec![list(vec![]), list(vec![]), list(vec![])]));
        }
        let h = gcd(f, g)?;
        let (a, b) = (quo(f, &h)?, quo(g, &h)?);
        Ok(Value::Tuple(vec![list(h), list(a), list(b)]))
    }

    /// `gf_gcdex(f, g, 0)`.
    pub fn gcdex(f: &[BigInt], g: &[BigInt]) -> Result<Value> {
        if f.is_empty() && g.is_empty() {
            return Ok(Value::Tuple(vec![
                list(vec![BigInt::from(1)]),
                list(vec![]),
                list(vec![]),
            ]));
        }
        let (p0, _) = monic(f)?;
        let (p1, _) = monic(g)?;
        Err(invert(if f.is_empty() { &p1 } else { &p0 }))
    }

    /// `gf_factor(f, 0)`.
    pub fn factor(f: &[BigInt]) -> Result<Value> {
        let (lc, f) = monic(f)?;
        if f.len() < 2 {
            return Ok(Value::Tuple(vec![
                Value::Int(bela_core::Integer::from_big(lc)),
                Value::List(vec![]),
            ]));
        }
        Err(division_by_zero())
    }
}

/// The polynomial as given (its coefficients as ints, unreduced).
fn raw(ctx: &Ctx<'_>, f: &Value) -> Result<Vec<BigInt>> {
    ints(ctx, f)
}

macro_rules! zero_binary {
    ($($stat:ident $name:ident => $z:expr;)*) => {$(
        dfn!($stat, "galoistools", ctx, $name(f: obj, g: obj, p: obj, K: obj) => {
            if zero_modulus(ctx, &p)? {
                #[allow(clippy::redundant_closure_call)]
                return ($z)(&raw(ctx, &f)?, &raw(ctx, &g)?);
            }
            let p = modulus(ctx, &p)?;
            gf::$name(&gf_in(ctx, &f, p)?, &gf_in(ctx, &g, p)?, p)
        });
    )*};
}

zero_binary! {
    GF_REM gf_rem => |f: &[BigInt], g: &[BigInt]| Ok(zero::list(zero::div(f, g)?.1));
    GF_QUO gf_quo => |f: &[BigInt], g: &[BigInt]| Ok(zero::list(zero::quo(f, g)?));
    GF_GCD gf_gcd => |f: &[BigInt], g: &[BigInt]| Ok(zero::list(zero::gcd(f, g)?));
    GF_LCM gf_lcm => |f: &[BigInt], g: &[BigInt]| Ok(zero::list(zero::lcm(f, g)?));
    GF_DIV gf_div => |f: &[BigInt], g: &[BigInt]| {
        let (q, r) = zero::div(f, g)?;
        Ok(Value::Tuple(vec![zero::list(q), zero::list(r)]))
    };
    GF_COFACTORS gf_cofactors => zero::cofactors;
    GF_GCDEX gf_gcdex => zero::gcdex;
}

dfn!(GF_FACTOR, "galoistools", ctx, gf_factor(f: obj, p: obj, K: obj) => {
    if zero_modulus(ctx, &p)? {
        return zero::factor(&raw(ctx, &f)?);
    }
    let p = modulus(ctx, &p)?;
    // gf_monic returns the caller's leading coefficient, not its residue.
    // Keep that separate from the reduced coefficients used by the engine.
    let f = raw(ctx, &f)?;
    let lc = f.first().cloned().unwrap_or_default();
    let modulus = BigInt::from(p);
    let reduced = f.iter().map(|a| a.mod_floor(&modulus).to_u64().unwrap()).collect::<Vec<_>>();
    gf::gf_factor(&reduced, p).map(|(_, factors)| (lc, factors))
});

dfn!(GF_MONIC, "galoistools", ctx, gf_monic(f: obj, p: obj, K: obj) => {
    if zero_modulus(ctx, &p)? {
        let (lc, f) = zero::monic(&raw(ctx, &f)?)?;
        return Ok(Value::Tuple(vec![Value::Int(bela_core::Integer::from_big(lc)), zero::list(f)]));
    }
    let p = modulus(ctx, &p)?;
    gf::gf_monic(&gf_in(ctx, &f, p)?, p)
});

dfn!(GF_QUO_GROUND, "galoistools", ctx, gf_quo_ground(f: obj, a: obj, p: obj, K: obj) => {
    if zero_modulus(ctx, &p)? {
        return Err(zero::invert(&big(ctx, &a)?));
    }
    let p = modulus(ctx, &p)?;
    gf::gf_quo_ground(&gf_in(ctx, &f, p)?, residue(ctx, &a, p)?, p)
});

// These operate on arbitrary caller containers, not reduced GF polynomials.
pub static GF_DEGREE: crate::Op = crate::Op::function(
    "gf_degree",
    "sympy.polys.galoistools.gf_degree",
    &[crate::op::pos("f", crate::Ty::Any)],
    crate::Ty::Any,
    |c, a| {
        Ok(Value::Int(
            (BigInt::from(c.host.sequence_len(&a.value(0))?) - 1_u8).into(),
        ))
    },
)
.borrow_objects()
.fast(crate::Fast::Dense(crate::DenseFast::GfDegree));
fn edge(c: &Ctx<'_>, a: &crate::Args, index: i64) -> Result<Value> {
    let f = a.value(0);
    if c.truthy(&f)? {
        c.host.item_object(c, &f, &Value::int(index))
    } else {
        match a.value(1) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let domain = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Value::element(&domain, domain.zero()))
            }
            value => c.host.get_attr(&value, "zero"),
        }
    }
}
macro_rules! edge_op {
    ($stat:ident,$name:literal,$index:expr,$fast:ident) => {
        pub static $stat: crate::Op = crate::Op::function(
            $name,
            concat!("sympy.polys.galoistools.", $name),
            &[
                crate::op::pos("f", crate::Ty::Any),
                crate::op::pos("K", crate::Ty::Any),
            ],
            crate::Ty::Any,
            |c, a| edge(c, a, $index),
        )
        .borrow_objects()
        .fast(crate::Fast::Dense(crate::DenseFast::$fast));
    };
}
edge_op!(GF_LC, "gf_LC", 0, LC);
edge_op!(GF_TC, "gf_TC", -1, TC);

//! The `IPolys` methods over `GF(p)` (`R.gf_add(f, g)`, ...): SymPy's
//! bodies convert the ring's elements with `to_gf_dense` (the symmetric
//! integer coefficients, stripped), call the `galoistools` function with
//! `self.domain.mod` and `self.domain.dom` (`ZZ`), and convert the result
//! back with `from_gf_dense`.
//!
//! Each method is declared with SymPy's signature, a call spec and the
//! shape of its result. The spec lists the function's arguments in
//! SymPy's evaluation order: `g` the next method parameter through
//! `to_gf_dense`, `G` a list of them, `a` the next parameter as is, `_` the
//! next parameter skipped (SymPy drops it), `m` the modulus, `d` the
//! ground domain `ZZ`, `k` the method's optional parameters passed by
//! keyword. A ring over another domain fails on `self.domain.dom` or
//! `self.domain.mod`, as SymPy's.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::{Arc, OnceLock};

use num_bigint::BigInt;
use num_integer::Integer as _;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::ff::FFDom;
use bela_polys::rings::PolyRing;

use super::items;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::Op;
use crate::value::Value;

/// How a method's result maps back to the ring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GfOut {
    /// As is.
    Raw,
    /// `from_gf_dense(res)`.
    Poly,
    /// A tuple of `from_gf_dense`s.
    Polys,
    /// `[from_gf_dense(g) for g in res]`.
    List,
    /// `[(from_gf_dense(g), k) for g, k in res]`.
    Factors,
    /// `coeff, factors = res`; `coeff, [(from_gf_dense(g), k) ...]`.
    CoeffFactors,
    /// `coeff, factors = res`; `coeff, [from_gf_dense(g) ...]`.
    CoeffList,
}

/// The class name of a domain (as `self.domain`'s `AttributeError`
/// names it).
fn class_name(k: &Dom) -> &'static str {
    match k {
        Dom::ZZ => "IntegerRing",
        Dom::QQ => "RationalField",
        Dom::ZZ_I => "GaussianIntegerRing",
        Dom::QQ_I => "GaussianRationalField",
        Dom::Poly(_) => "PolynomialRing",
        Dom::Frac(_) => "FractionField",
        Dom::Alg(_) => "AlgebraicField",
        Dom::RR(_) => "RealField",
        Dom::CC(_) => "ComplexField",
        _ => "ExpressionDomain",
    }
}

/// `self.domain` as `GF(p)`, or SymPy's `AttributeError` for `attr`.
fn ff<'a>(r: &'a Arc<PolyRing>, attr: &str) -> Result<&'a Arc<FFDom>> {
    match &r.dom {
        Dom::FF(f) => Ok(f),
        k => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute '{attr}'",
            class_name(k)
        )))),
    }
}

/// `gf_strip(f)` of integers: the leading zeros dropped.
fn strip(mut f: Vec<BigInt>) -> Vec<BigInt> {
    let k = f
        .iter()
        .take_while(|c| c.sign() == num_bigint::Sign::NoSign)
        .count();
    f.drain(..k);
    f
}

fn ints_value(f: Vec<BigInt>) -> Value {
    Value::List(f.into_iter().map(|c| Value::Int(c.into())).collect())
}

fn big(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        v => Ok(ctx.host.int(v)?.to_big()),
    }
}

/// `R.to_gf_dense(f)`: `gf_strip([K.dom.convert(c, K) for c in
/// R.wrap(f).to_dense()])`.
fn to_gf_dense(ctx: &Ctx<'_>, r: &Arc<PolyRing>, f: &Value) -> Result<Value> {
    let k = Dom::Poly(r.clone());
    let p = match super::super::dense::coef_in(ctx, f, &k)? {
        Coef::Poly(p) => p,
        c => {
            return Err(NativeError::Core(Error::Type(format!(
                "expected an element of {}, got {}",
                k.name(),
                crate::elements::sstr(&k, &c)?
            ))));
        }
    };
    let bela_polys::densebasic::Dmp::L(cs) = p.to_dense() else {
        return Err(NativeError::Core(Error::NotImplemented(
            "to_gf_dense of a multivariate ring".into(),
        )));
    };
    if cs.is_empty() {
        // The comprehension never reads `self.domain.dom`.
        return Ok(Value::List(vec![]));
    }
    let field = ff(r, "dom")?;
    let cs = cs
        .iter()
        .map(|c| match c {
            Coef::Mod(v) => field.to_int(v),
            _ => BigInt::default(),
        })
        .collect();
    Ok(ints_value(strip(cs)))
}

/// `R.from_gf_dense(f)`: `R.from_dict(dmp_to_dict(f, ngens - 1, ZZ))`,
/// which converts the nonzero coefficients from the constant term up (a
/// tuple-valued result, such as `gf_rshift`'s, fails on its last item, as
/// SymPy's).
fn from_gf_dense(ctx: &Ctx<'_>, r: &Arc<PolyRing>, f: &Value) -> Result<Value> {
    if r.ngens() == 1 {
        for c in items(ctx, f)?.iter().rev() {
            if !matches!(c, Value::Int(_) | Value::Bool(_)) && ctx.truthy(c)? {
                crate::elements::convert(ctx, c, &r.dom)?;
            }
        }
    }
    super::from_dense(ctx, r, f)
}

/// A function SymPy's adapter runs in Python (`galoistools`' protocol
/// helpers), as the `IPolys` methods call them.
fn local(ctx: &Ctx<'_>, name: &str, args: &[Value], kw: &[(&str, Value)]) -> Result<Value> {
    let n = args.len();
    let arity = |want: usize, plural: &str| -> Result<()> {
        if n == want {
            Ok(())
        } else {
            Err(NativeError::Core(Error::Type(format!(
                "{name}() takes {want} positional argument{plural} but {n} were given"
            ))))
        }
    };
    let list =
        |v: &Value| -> Result<Vec<BigInt>> { items(ctx, v)?.iter().map(|c| big(ctx, c)).collect() };
    match name {
        "gf_degree" => {
            arity(1, "")?;
            Ok(Value::int(items(ctx, &args[0])?.len() as i64 - 1))
        }
        "gf_LC" | "gf_TC" => {
            let f = items(ctx, &args[0])?;
            let c = if name == "gf_LC" { f.first() } else { f.last() };
            Ok(c.cloned().unwrap_or(Value::int(0)))
        }
        "gf_strip" => {
            arity(1, "")?;
            Ok(ints_value(strip(list(&args[0])?)))
        }
        "gf_from_int_poly" => {
            let p = big(ctx, &args[1])?;
            if p.sign() == num_bigint::Sign::NoSign {
                return Err(NativeError::Core(Error::ZeroDivision(
                    "integer modulo by zero".into(),
                )));
            }
            let f = list(&args[0])?.iter().map(|a| a.mod_floor(&p)).collect();
            Ok(ints_value(strip(f)))
        }
        // `gf_to_int_poly(f, p, symmetric=True)`.
        _ => {
            let symmetric = match kw.iter().find(|(k, _)| *k == "symmetric") {
                Some((_, v)) => ctx.truthy(v)?,
                None => true,
            };
            if !symmetric {
                return Ok(args[0].clone());
            }
            let p = big(ctx, &args[1])?;
            let half = p.div_floor(&BigInt::from(2));
            let f = list(&args[0])?
                .into_iter()
                .map(|a| if a <= half { a } else { a - &p })
                .collect();
            Ok(ints_value(f))
        }
    }
}

/// A method's kernel: the arguments per `spec`, the function `target`
/// (`=` the identity, `*name` a local helper, else the table's), the
/// result per `out`.
pub fn call(
    ctx: &Ctx<'_>,
    a: &Args,
    func: &'static OnceLock<Option<&'static Op>>,
    name: &str,
    target: &str,
    spec: &str,
    out: GfOut,
) -> Result<Value> {
    let (r, _) = ctx.poly_ring(&a.value(0))?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "descriptor '{name}' requires a 'PolyRing' object but received a '{}'",
            ctx.host.type_name(&a.value(0))
        )))
    })?;
    let params = &a.op.params[1..];
    let required = params.iter().filter(|p| p.default.is_none()).count();
    let mut next = 1;
    let mut positional = vec![];
    let mut keywords: Vec<(&'static str, Value)> = vec![];
    for c in spec.chars() {
        match c {
            'g' | 'G' | 'a' | '_' => {
                let v = a.value(next);
                next += 1;
                match c {
                    'g' => positional.push(to_gf_dense(ctx, &r, &v)?),
                    'G' => positional.push(Value::List(
                        items(ctx, &v)?
                            .iter()
                            .map(|x| to_gf_dense(ctx, &r, x))
                            .collect::<Result<_>>()?,
                    )),
                    'a' => positional.push(v),
                    _ => {}
                }
            }
            'm' => positional.push(Value::Int(ff(&r, "mod")?.p.clone().into())),
            'd' => {
                ff(&r, "dom")?;
                positional.push(Value::Domain(Dom::ZZ));
            }
            _ => {
                for (i, p) in params.iter().enumerate().skip(required) {
                    if let Some(v) = a.given(i + 1) {
                        keywords.push((p.name, v.clone()));
                    }
                }
            }
        }
    }
    let res = match target.strip_prefix('*') {
        _ if target == "=" => positional.remove(0),
        Some(helper) => local(ctx, helper, &positional, &keywords)?,
        None => {
            let f = func
                .get_or_init(|| crate::ops::find(target))
                .ok_or_else(|| NativeError::Core(Error::NotImplemented(target.to_string())))?;
            let args = crate::bind::bind(f, positional, keywords)?;
            f.run(ctx, &args)?
        }
    };
    out_of(ctx, &r, out, res)
}

/// Python's `x, y = v` of a sequence.
fn unpack2(ctx: &Ctx<'_>, v: &Value) -> Result<(Value, Value)> {
    let it = items(ctx, v)?;
    match it.len() {
        2 => Ok((it[0].clone(), it[1].clone())),
        n if n > 2 => Err(NativeError::Core(Error::InvalidArgument(format!(
            "too many values to unpack (expected 2, got {n})"
        )))),
        n => Err(NativeError::Core(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {n})"
        )))),
    }
}

fn out_of(ctx: &Ctx<'_>, r: &Arc<PolyRing>, out: GfOut, res: Value) -> Result<Value> {
    let poly = |x: &Value| from_gf_dense(ctx, r, x);
    let list = |x: &Value| -> Result<Value> {
        Ok(Value::List(
            items(ctx, x)?.iter().map(poly).collect::<Result<_>>()?,
        ))
    };
    let factors = |x: &Value| -> Result<Value> {
        let mut v = vec![];
        for it in items(ctx, x)? {
            let (g, k) = unpack2(ctx, &it)?;
            v.push(Value::Tuple(vec![poly(&g)?, k]));
        }
        Ok(Value::List(v))
    };
    Ok(match out {
        GfOut::Raw => res,
        GfOut::Poly => poly(&res)?,
        GfOut::Polys => Value::Tuple(items(ctx, &res)?.iter().map(poly).collect::<Result<_>>()?),
        GfOut::List => list(&res)?,
        GfOut::Factors => factors(&res)?,
        GfOut::CoeffFactors => {
            let (c, fs) = unpack2(ctx, &res)?;
            Value::Tuple(vec![c, factors(&fs)?])
        }
        GfOut::CoeffList => {
            let (c, fs) = unpack2(ctx, &res)?;
            Value::Tuple(vec![c, list(&fs)?])
        }
    })
}

macro_rules! gfpoly {
    ($stat:ident, $name:literal, $target:literal, $spec:literal, $out:ident, [$($p:expr),*]) => {
        pub static $stat: Op = Op::method(
            concat!("IPolys.", $name),
            concat!("sympy.polys.compatibility.IPolys.", $name),
            "IPolys",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            {
                fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
                    static FUNC: OnceLock<Option<&'static Op>> = OnceLock::new();
                    call(ctx, a, &FUNC, $name, $target, $spec, GfOut::$out)
                }
                kernel
            },
        );
    };
}

#[path = "gf/methods.rs"]
pub mod methods;
pub use methods::*;

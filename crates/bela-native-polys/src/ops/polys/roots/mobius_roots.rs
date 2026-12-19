//! Public continued-fraction root kernels over ordinary tuple/list values.
//! Uses the engine's existing Vincent isolation/refinement, without receiver profiles.
use super::dense::{coef_in, perr};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    op::{Lit, opt, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys_roots::{self as ri, real, refine};

fn rational(c: &Ctx<'_>, v: &Value) -> Result<BigRational> {
    match coef_in(c, v, &Dom::QQ)? {
        Coef::Rat(q) => Ok(q),
        Coef::Int(n) => Ok(n.into()),
        _ => unreachable!("rational codec"),
    }
}
fn option(c: &Ctx<'_>, v: Value) -> Result<Option<BigRational>> {
    if v.is_none() {
        Ok(None)
    } else {
        rational(c, &v).map(Some)
    }
}
fn interval((s, t): ri::Interval) -> Value {
    Value::Tuple(vec![
        Value::element(&Dom::QQ, Coef::Rat(s)),
        Value::element(&Dom::QQ, Coef::Rat(t)),
    ])
}
fn fields(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if let Value::List(items) | Value::Tuple(items) = v {
        return Ok(items.clone());
    }
    let iterator = c.host.iterator(v)?;
    let mut items = vec![];
    while let Some(item) = c.host.next_object(&iterator)? {
        items.push(item);
    }
    Ok(items)
}

fn mobius(c: &Ctx<'_>, v: &Value, allow_interval: bool) -> Result<(ri::Mobius, BigInt)> {
    let xs = fields(c, v)?;
    if allow_interval && xs.len() == 2 {
        return Ok((
            refine::mobius_from_interval(&rational(c, &xs[0])?, &rational(c, &xs[1])?),
            BigInt::one(),
        ));
    }
    if xs.len() != 4 {
        return Err(Error::InvalidArgument(if xs.len() < 4 {
            format!("not enough values to unpack (expected 4, got {})", xs.len())
        } else {
            "too many values to unpack (expected 4)".into()
        })
        .into());
    }
    let qs = xs
        .iter()
        .map(|x| rational(c, x))
        .collect::<Result<Vec<_>>>()?;
    let d = qs.iter().fold(BigInt::one(), |d, q| d.lcm(q.denom()));
    let m = std::array::from_fn(|i| qs[i].numer() * (&d / qs[i].denom()));
    Ok((m, d))
}
fn polynomial(c: &Ctx<'_>, f: &Value, k: &Dom) -> Result<(Vec<BigInt>, BigInt)> {
    let coeffs = fields(c, f)?
        .iter()
        .map(|v| coef_in(c, v, k))
        .collect::<Result<Vec<_>>>()?;
    if !matches!(k, Dom::ZZ | Dom::QQ) {
        return Err(Error::NotImplemented(String::new()).into());
    }
    let (den, ints) = bela_polys::densetools::dup_clear_denoms(&coeffs, k, Some(&Dom::ZZ), true);
    let Coef::Int(den) = den else {
        unreachable!("integer denominator")
    };
    Ok((ri::zpoly::from_coefs(&ints), den))
}
fn pair(f: Vec<BigInt>, m: ri::Mobius, k: &Dom, fd: &BigInt, md: &BigInt) -> Value {
    let f = f
        .into_iter()
        .map(|n| {
            Value::element(
                k,
                if matches!(k, Dom::ZZ) {
                    Coef::Int(n)
                } else {
                    Coef::Rat(BigRational::new(n, fd.clone()))
                },
            )
        })
        .collect();
    let m = m
        .into_iter()
        .map(|n| {
            if md.is_one() {
                Value::Int(n.into())
            } else {
                Value::element(&Dom::QQ, Coef::Rat(BigRational::new(n, md.clone())))
            }
        })
        .collect();
    Value::Tuple(vec![Value::List(f), Value::Tuple(m)])
}
fn finite(m: &ri::Mobius) -> Result<()> {
    if m[2].is_zero() || m[3].is_zero() {
        Err(Error::ZeroDivision("zero denominator".into()).into())
    } else {
        Ok(())
    }
}
fn bound_domain(f: &[BigInt], k: &Dom) -> Result<()> {
    // Source's LMQ bound invokes K.log only on mixed signs; QQ.log is abstract.
    if !matches!(k, Dom::ZZ)
        && f.iter().any(Signed::is_positive)
        && f.iter().any(Signed::is_negative)
    {
        return Err(Error::NotImplemented(String::new()).into());
    }
    Ok(())
}
fn needs_step(m: &ri::Mobius, r: refine::Refinement<'_>) -> Result<bool> {
    if m[2].is_zero() {
        return Ok(true);
    }
    finite(m)?;
    if m[0] == m[1] && m[2] == m[3] {
        return Ok(false);
    }
    let (s, t) = refine::mobius_to_interval(m);
    let wide = r.eps.is_none_or(|eps| &t - &s >= *eps);
    let refine = match (r.eps, r.steps) {
        (Some(_), Some(n)) => n > 0 && wide,
        (Some(_), None) => wide,
        (None, Some(n)) => n > 0,
        _ => false,
    };
    Ok(refine || r.disjoint.is_some_and(|x| s < *x && *x < t))
}
fn run(c: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let ki = if kind < 2 {
        2
    } else if kind == 2 {
        3
    } else {
        1
    };
    let k = super::domains::dom(c, &a.value(ki))?;
    if kind == 0 {
        let (m, md) = mobius(c, &a.value(1), false)?;
        if m[0] == m[1] && m[2] == m[3] {
            return Ok(Value::Tuple(vec![
                a.value(0),
                Value::Tuple(fields(c, &a.value(1))?),
            ]));
        }
        let (f, fd) = polynomial(c, &a.value(0), &k)?;
        bound_domain(&f, &k)?;
        let (f, m) = refine::step_refine(f, m, c.truthy(&a.value(3))?);
        return Ok(pair(f, m, &k, &fd, &md));
    }
    let (f, fd) = polynomial(c, &a.value(0), &k)?;
    if kind <= 2 {
        let base = if kind == 1 { 3 } else { 4 };
        let eps = option(c, a.value(base))?;
        let steps = if a.value(base + 1).is_none() {
            None
        } else {
            let n = c.host.index_integer(&a.value(base + 1))?.to_big();
            Some(if n.is_negative() {
                0
            } else {
                n.to_usize().unwrap_or(usize::MAX)
            })
        };
        let disjoint = option(c, a.value(base + 2))?;
        let fast = c.truthy(&a.value(base + 3))?;
        let r = refine::Refinement {
            eps: eps.as_ref(),
            steps,
            disjoint: disjoint.as_ref(),
            fast,
        };
        if kind == 2 {
            let s = rational(c, &a.value(1))?;
            let t = rational(c, &a.value(2))?;
            if !matches!(k, Dom::ZZ) {
                let m = refine::mobius_from_interval(&s, &t);
                let transformed = ri::zpoly::transform(&f, &m);
                if ri::zpoly::sign_variations(&transformed) == 1 && needs_step(&m, r)? {
                    bound_domain(&transformed, &k)?;
                }
            }
            return refine::outer_refine(&f, &s, &t, r)
                .map(interval)
                .map_err(perr);
        }
        let (m, md) = mobius(c, &a.value(1), true)?;
        if !needs_step(&m, r)? {
            return if c.truthy(&a.value(7))? {
                let original = fields(c, &a.value(1))?;
                let fields = if original.len() == 4 {
                    original
                } else {
                    m.iter().cloned().map(|n| Value::Int(n.into())).collect()
                };
                Ok(Value::Tuple(vec![a.value(0), Value::Tuple(fields)]))
            } else {
                Ok(interval(refine::mobius_to_interval(&m)))
            };
        }
        bound_domain(&f, &k)?;
        let (f, m) = refine::inner_refine(f, m, r);
        if c.truthy(&a.value(7))? {
            Ok(pair(f, m, &k, &fd, &md))
        } else {
            finite(&m)?;
            Ok(interval(refine::mobius_to_interval(&m)))
        }
    } else {
        let (ei, ii, si, fi, mi) = match kind {
            3 => (2, None, None, 3, None),
            4 => (2, Some(3), Some(4), 5, Some(6)),
            _ => (4, Some(2), Some(3), 5, Some(6)),
        };
        let eps = option(c, a.value(ei))?;
        let inf = ii.map(|i| option(c, a.value(i))).transpose()?.flatten();
        let sup = si.map(|i| option(c, a.value(i))).transpose()?.flatten();
        let fast = c.truthy(&a.value(fi))?;
        let as_mobius = kind == 3
            || mi
                .map(|i| c.truthy(&a.value(i)))
                .transpose()?
                .unwrap_or(false);
        if (kind == 4 && sup.as_ref().is_some_and(Signed::is_negative))
            || (kind == 5 && inf.as_ref().is_some_and(|q| !q.is_negative()))
        {
            return Ok(Value::List(vec![]));
        }
        let sign_f = if kind == 5 {
            ri::zpoly::mirror(&f)
        } else {
            f.clone()
        };
        if ri::zpoly::sign_variations(&sign_f) != 0 {
            bound_domain(&sign_f, &k)?;
        }
        let bounds = real::Bounds {
            inf: inf.as_ref(),
            sup: sup.as_ref(),
        };
        let roots = match kind {
            3 => real::inner_isolate_real_roots(f, eps.as_ref(), fast),
            4 => real::inner_isolate_positive_roots(&f, eps.as_ref(), bounds, fast),
            _ => real::inner_isolate_negative_roots(&f, eps.as_ref(), bounds, fast),
        };
        roots
            .into_iter()
            .map(|(f, m)| {
                if as_mobius {
                    Ok(pair(f, m, &k, &fd, &BigInt::one()))
                } else {
                    finite(&m)?;
                    let (s, t) = refine::mobius_to_interval(&m);
                    Ok(interval(if kind == 5 { (-t, -s) } else { (s, t) }))
                }
            })
            .collect::<Result<Vec<_>>>()
            .map(Value::List)
    }
}
macro_rules! operation{($stat:ident,$name:literal,$kind:expr,[$($p:expr),*])=>{pub static $stat:Op=Op::function($name,concat!("sympy.polys.rootisolation.",$name),&[$($p),*],Ty::Any,|c,a|run(c,a,$kind)).borrow_objects();};}
operation!(
    STEP,
    "dup_step_refine_real_root",
    0,
    [
        pos("f", Ty::Any),
        pos("M", Ty::Any),
        pos("K", Ty::Any),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
operation!(
    INNER,
    "dup_inner_refine_real_root",
    1,
    [
        pos("f", Ty::Any),
        pos("M", Ty::Any),
        pos("K", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("disjoint", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);
operation!(
    OUTER,
    "dup_outer_refine_real_root",
    2,
    [
        pos("f", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        pos("K", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("disjoint", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
operation!(
    ISOLATE,
    "dup_inner_isolate_real_roots",
    3,
    [
        pos("f", Ty::Any),
        pos("K", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
operation!(
    POSITIVE,
    "dup_inner_isolate_positive_roots",
    4,
    [
        pos("f", Ty::Any),
        pos("K", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);
operation!(
    NEGATIVE,
    "dup_inner_isolate_negative_roots",
    5,
    [
        pos("f", Ty::Any),
        pos("K", Ty::Any),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("eps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);

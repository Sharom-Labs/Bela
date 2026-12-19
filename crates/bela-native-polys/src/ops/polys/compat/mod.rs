//! The dense functions as methods of a polynomial ring (SymPy's
//! `IPolys`, `sympy/polys/compatibility.py`): `R.dmp_gcd(f, g)` converts
//! the ring's elements to dense polynomials, calls the table's
//! `dmp_gcd(f, g, u, K)` and converts the result back to the ring.
//!
//! Each method is declared with SymPy's signature, the kinds of its
//! arguments and the shape of its result:
//!
//! - argument kinds: `p` an element of the ring, `P` a list of them, `t`
//!   an element of `R[1:]`, `U` a list of elements of `R[:1]`, `M` a list
//!   of elements of `R[1:]`, `T` a list of `(element of R[1:], k)`, `-`
//!   as is. A leading `!` drops the `u` argument of a `dmp_` function,
//!   `#` the domain. The required parameters are passed by position,
//!   then `u` (for `dmp_`) and the domain, then the optional parameters
//!   by keyword, as SymPy's methods pass them.
//! - results: see [`Out`].

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::{Arc, OnceLock};

use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::PolyRing;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::Op;
use crate::value::Value;

/// How a method's result maps back to the ring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Out {
    /// As is.
    Raw,
    /// A polynomial of the ring.
    Poly,
    /// A polynomial of `R[1:]` when it is a list, else as is.
    Lower,
    /// A tuple of polynomials.
    Polys,
    /// A list of polynomials.
    List,
    /// `(coeff, [(poly, k), ...])`.
    CoeffFactors,
    /// `[(poly, k), ...]`.
    Factors,
    /// `(coeff, [poly, ...])`.
    CoeffList,
    /// A tuple whose first item is as is and the rest are polynomials.
    RawPolys,
    /// A tuple whose first item is `Lower` and the rest polynomials.
    LowerPolys,
    /// `(prs, sres)`: a list of polynomials and as is.
    ListRaw,
    /// `(res, prs)`: `Lower` and a list of polynomials.
    LowerList,
    /// `dup_cancel`: two polynomials, or two raw and two polynomials.
    Cancel,
    /// A polynomial of `R.drop(j)`, `j` the last argument.
    DropJ,
    /// `dmp_eval_tail`: of `R[:-len(A)]` when a list.
    Tail,
    /// `None` or a list of polynomials.
    OptList,
    /// A polynomial of `R.to_ground()` (`dmp_norm`).
    Ground,
    /// `(s, F, R)` with `F` of the ring and `R` of `R.to_ground()`.
    NormPolys,
    /// `dmp_zz_wang_lead_coeffs`: a polynomial, a list of polynomials of
    /// `R[:1]` and a list of polynomials of `R[1:]`.
    WangLC,
}

use Out::*;

/// The ring `R[lo..hi]`.
fn sub_ring(r: &Arc<PolyRing>, lo: usize, hi: usize) -> Arc<PolyRing> {
    PolyRing::with_order(r.symbols[lo..hi].to_vec(), r.dom.clone(), r.order)
}

/// The ring over the ground domain (`R.to_ground()`, and `QQ` for an
/// algebraic field).
fn ground_ring(r: &Arc<PolyRing>) -> Arc<PolyRing> {
    let dom = match &r.dom {
        Dom::Poly(g) | Dom::Frac(g) => g.dom.clone(),
        Dom::ZZ_I => Dom::ZZ,
        _ => Dom::QQ,
    };
    PolyRing::with_order(r.symbols.clone(), dom, r.order)
}

/// `R.to_dense(f)`: an element of the ring as a dense polynomial value.
fn dense(ctx: &Ctx<'_>, r: &Arc<PolyRing>, f: &Value) -> Result<Value> {
    let k = Dom::Poly(r.clone());
    let p = match super::dense::coef_in(ctx, f, &k)? {
        Coef::Poly(p) => p,
        c => {
            return Err(NativeError::Core(Error::Type(format!(
                "expected an element of {}, got {}",
                k.name(),
                crate::elements::sstr(&k, &c)?
            ))));
        }
    };
    super::dense::IntoVal::val(p.to_dense(), ctx, Some(&r.dom))
}

/// `R[lo..hi].to_dense(f)`, or `f` as is when that ring has no
/// generators.
fn sub_dense(ctx: &Ctx<'_>, r: &Arc<PolyRing>, lo: usize, hi: usize, f: &Value) -> Result<Value> {
    if hi <= lo {
        return Ok(f.clone());
    }
    dense(ctx, &sub_ring(r, lo, hi), f)
}

/// `R.from_dense(f)`.
fn from_dense(ctx: &Ctx<'_>, r: &Arc<PolyRing>, f: &Value) -> Result<Value> {
    struct Host<'a, 'ctx> {
        context: &'a Ctx<'ctx>,
        domain: &'a Dom,
    }
    impl bela_polys::rings::dense_source::DenseSourceHost for Host<'_, '_> {
        type Value = Value;
        type Error = crate::NativeError;
        fn length(&self, value: &Value) -> Result<usize> {
            self.context.host.sequence_len(value)
        }
        fn item(&self, value: &Value, index: usize) -> Result<Value> {
            self.context.host.sequence_item(value, index)
        }
        fn truth(&self, value: &Value) -> Result<bool> {
            self.context.host.truthy(value)
        }
        fn coefficient(&self, value: &Value) -> Result<Coef> {
            super::dense::coef_in(self.context, value, self.domain)
        }
    }
    let host = Host {
        context: ctx,
        domain: &r.dom,
    };
    let polynomial = bela_polys::rings::dense_source::from_dense(r, &host, f)?;
    Ok(Value::element(
        &Dom::Poly(r.clone()),
        Coef::Poly(Arc::new(polynomial)),
    ))
}

/// `R[lo..hi].from_dense(f)` when `f` is a list (and the ring has
/// generators), else `f` as is.
fn from_sub(ctx: &Ctx<'_>, r: &Arc<PolyRing>, lo: usize, hi: usize, f: &Value) -> Result<Value> {
    if hi <= lo
        || !(matches!(f, Value::List(_))
            || crate::object::list::of(f).is_some()
            || ctx.host.instance_of(f, &Value::Builtin("list"))?)
    {
        return Ok(f.clone());
    }
    from_dense(ctx, &sub_ring(r, lo, hi), f)
}

fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

fn item(ctx: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    items(ctx, v)?
        .get(i)
        .cloned()
        .ok_or_else(|| NativeError::Core(Error::Index("tuple index out of range".into())))
}

/// A method's argument in the dense form its function takes.
fn arg_in(ctx: &Ctx<'_>, r: &Arc<PolyRing>, kind: u8, a: &Value) -> Result<Value> {
    let n = r.ngens();
    Ok(match kind {
        b'p' => dense(ctx, r, a)?,
        b'P' => Value::List(
            items(ctx, a)?
                .iter()
                .map(|x| dense(ctx, r, x))
                .collect::<Result<_>>()?,
        ),
        b't' => sub_dense(ctx, r, 1, n, a)?,
        b'U' | b'M' | b'T' => {
            let (lo, hi) = if kind == b'U' { (0, 1) } else { (1, n) };
            let mut v = vec![];
            for x in items(ctx, a)? {
                v.push(if kind == b'T' {
                    Value::Tuple(vec![
                        sub_dense(ctx, r, lo, hi, &item(ctx, &x, 0)?)?,
                        item(ctx, &x, 1)?,
                    ])
                } else {
                    sub_dense(ctx, r, lo, hi, &x)?
                });
            }
            Value::List(v)
        }
        _ => a.clone(),
    })
}

/// The method's result mapped back to the ring.
fn out_of(ctx: &Ctx<'_>, r: &Arc<PolyRing>, out: Out, res: Value, a: &Args) -> Result<Value> {
    let n = r.ngens();
    let poly = |x: &Value| -> Result<Value> {
        let value = from_dense(ctx, r, x)?;
        // Dense conversion is a mathematical transport, not a new source
        // parent. Retain the actual receiver for results in this ring.
        let Some(parent) = ctx.host.general_instance(&a.value(0))? else {
            return Ok(value);
        };
        if let Some(element) = crate::models::transport::elem(&(value)) {
            Ok(Value::Elem(Arc::new(crate::Element {
                rational_source: Default::default(),
                parent: Some(parent),
                dom: element.dom.clone(),
                coef: element.coef.clone(),
            })))
        } else {
            Ok(value)
        }
    };
    let list = |x: &Value| -> Result<Value> {
        Ok(Value::List(
            items(ctx, x)?.iter().map(poly).collect::<Result<_>>()?,
        ))
    };
    let lower = |x: &Value| from_sub(ctx, r, 1, n, x);
    let factors = |x: &Value| -> Result<Value> {
        let mut v = vec![];
        for it in items(ctx, x)? {
            v.push(Value::Tuple(vec![
                poly(&item(ctx, &it, 0)?)?,
                item(ctx, &it, 1)?,
            ]));
        }
        Ok(Value::List(v))
    };
    Ok(match out {
        Raw => res,
        Poly => poly(&res)?,
        Ground => from_dense(ctx, &ground_ring(r), &res)?,
        NormPolys => Value::Tuple(vec![
            item(ctx, &res, 0)?,
            poly(&item(ctx, &res, 1)?)?,
            from_dense(ctx, &ground_ring(r), &item(ctx, &res, 2)?)?,
        ]),
        Lower => lower(&res)?,
        Polys => Value::Tuple(items(ctx, &res)?.iter().map(poly).collect::<Result<_>>()?),
        List => list(&res)?,
        OptList => {
            if res.is_none() {
                res
            } else {
                list(&res)?
            }
        }
        CoeffFactors => Value::Tuple(vec![item(ctx, &res, 0)?, factors(&item(ctx, &res, 1)?)?]),
        Factors => factors(&res)?,
        CoeffList => Value::Tuple(vec![item(ctx, &res, 0)?, list(&item(ctx, &res, 1)?)?]),
        RawPolys | LowerPolys => {
            let it = items(ctx, &res)?;
            let head = if out == LowerPolys {
                lower(&it[0])?
            } else {
                it[0].clone()
            };
            let mut v = vec![head];
            for x in &it[1..] {
                v.push(poly(x)?);
            }
            Value::Tuple(v)
        }
        ListRaw => Value::Tuple(vec![list(&item(ctx, &res, 0)?)?, item(ctx, &res, 1)?]),
        LowerList => Value::Tuple(vec![
            lower(&item(ctx, &res, 0)?)?,
            list(&item(ctx, &res, 1)?)?,
        ]),
        Cancel => {
            let it = items(ctx, &res)?;
            if it.len() == 2 {
                Value::Tuple(vec![poly(&it[0])?, poly(&it[1])?])
            } else {
                Value::Tuple(vec![
                    it[0].clone(),
                    it[1].clone(),
                    poly(&it[2])?,
                    poly(&it[3])?,
                ])
            }
        }
        DropJ => {
            let j = super::dense::usize_arg(ctx, &a.value(a.op.params.len() - 1), "j")?;
            let mut syms = r.symbols.clone();
            if j < syms.len() {
                syms.remove(j);
            }
            let ring = PolyRing::with_order(syms, r.dom.clone(), r.order);
            if matches!(res, Value::List(_)) && ring.ngens() > 0 {
                from_dense(ctx, &ring, &res)?
            } else {
                res
            }
        }
        WangLC => {
            let sub_list = |lo: usize, hi: usize, x: &Value| -> Result<Value> {
                Ok(Value::List(
                    items(ctx, x)?
                        .iter()
                        .map(|f| from_sub(ctx, r, lo, hi, f))
                        .collect::<Result<_>>()?,
                ))
            };
            Value::Tuple(vec![
                poly(&item(ctx, &res, 0)?)?,
                sub_list(0, 1, &item(ctx, &res, 1)?)?,
                sub_list(1, n, &item(ctx, &res, 2)?)?,
            ])
        }
        Tail => {
            let k = items(ctx, &a.value(2))?.len();
            from_sub(ctx, r, 0, n.saturating_sub(k), &res)?
        }
    })
}

/// A method's kernel: the receiver ring, the dense function `func`
/// (found once), the arguments converted per `kinds`, the result per
/// `out`.
fn call(
    ctx: &Ctx<'_>,
    a: &Args,
    func: &'static OnceLock<Option<&'static Op>>,
    name: &str,
    kinds: &str,
    out: Out,
) -> Result<Value> {
    let (r, _) = ctx.poly_ring(&a.value(0))?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "descriptor '{name}' requires a 'PolyRing' object but received a '{}'",
            ctx.host.type_name(&a.value(0))
        )))
    })?;
    // The F3 kernel already computes sparse polynomials. Avoid publishing a
    // mostly-zero dense grid only to read it back into this same ring.
    if name == "fateman_poly_F_3" && r.ngens() >= 2 && matches!(r.dom, Dom::ZZ | Dom::QQ) {
        let (f, g, h) = bela_polys::specialpolys::fateman_f3(&r);
        let parent = ctx.host.general_instance(&a.value(0))?;
        let dom = Dom::Poly(r);
        return Ok(Value::Tuple(
            [f, g, h]
                .into_iter()
                .map(|p| {
                    let coef = Coef::Poly(Arc::new(p));
                    match &parent {
                        Some(parent) => Value::Elem(Arc::new(crate::Element {
                            rational_source: Default::default(),
                            parent: Some(parent.clone()),
                            dom: dom.clone(),
                            coef,
                        })),
                        None => Value::element(&dom, coef),
                    }
                })
                .collect(),
        ));
    }
    let f = func
        .get_or_init(|| {
            crate::ops::find(match name {
                "dmp_LC" => "dup_LC",
                "dmp_TC" => "dup_TC",
                "fateman_poly_F_1" => "dmp_fateman_poly_F_1",
                "fateman_poly_F_2" => "dmp_fateman_poly_F_2",
                "fateman_poly_F_3" => "dmp_fateman_poly_F_3",
                n => n,
            })
        })
        .ok_or_else(|| NativeError::Core(Error::NotImplemented(name.to_string())))?;
    let (kinds, dmp) = match kinds.strip_prefix('!') {
        Some(k) => (k, false),
        None => (
            kinds,
            name.starts_with("dmp_") || name.starts_with("fateman_poly_"),
        ),
    };
    let (kinds, domain) = match kinds.strip_prefix('#') {
        Some(k) => (k, false),
        None => (kinds, true),
    };
    let kinds = kinds.replace('@', "");
    let mut positional = vec![];
    let mut keywords: Vec<(&'static str, Value)> = vec![];
    let params = &a.op.params[1..];
    for (i, p) in params.iter().enumerate() {
        let kind = kinds.as_bytes().get(i).copied().unwrap_or(b'-');
        if p.default.is_none() {
            positional.push(arg_in(ctx, &r, kind, &a.value(i + 1))?);
        } else if let Some(v) = a.given(i + 1) {
            keywords.push((p.name, arg_in(ctx, &r, kind, v)?));
        }
    }
    if dmp {
        positional.push(Value::int(r.ngens().saturating_sub(1) as i64));
    }
    if domain {
        positional.push(Value::Domain(r.dom.clone()));
    }
    let args = crate::bind::bind(f, positional, keywords)?;
    let res = f.run(ctx, &args)?;
    out_of(ctx, &r, out, res, a)
}

macro_rules! ipoly {
    ($stat:ident, $name:literal, $kinds:literal, $out:ident, [$($p:expr),*]) => {
        pub static $stat: Op = Op::method(
            concat!("IPolys.", $name),
            concat!("sympy.polys.compatibility.IPolys.", $name),
            "IPolys",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            {
                fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
                    static FUNC: OnceLock<Option<&'static Op>> = OnceLock::new();
                    call(ctx, a, &FUNC, $name, $kinds, $out)
                }
                kernel
            },
        );
    };
}

#[path = "methods.rs"]
pub mod methods;
pub use methods::*;
#[path = "ring.rs"]
pub mod ring;
pub use ring::*;
#[path = "gf.rs"]
pub mod gf;

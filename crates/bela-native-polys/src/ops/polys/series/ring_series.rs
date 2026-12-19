//! Shared sparse-ring series operations, over ordinary and Puiseux polynomials.
use super::{
    dense::{coef_in, perr},
    distributed::seq,
};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::ToPrimitive;
use std::sync::Arc;
use bela_core::{Error, Number};
use bela_polys::{
    domain::{Coef, Dom},
    puiseux::{PuiseuxPoly, Q},
    rings::SPoly,
};
use bela_polytools::ring_series::basic as b;
use bela_polytools::ring_series::elementary as el;
use bela_polytools::ring_series::inverse as inv;
use bela_polytools::ring_series::polynomial::PolynomialSeries;
use bela_polytools::ring_series::series::Series;
use bela_polytools::ring_series::trig as tr;

pub use bela_native_poly_values::PuiseuxValue;

fn uout(p: PuiseuxPoly, source: Option<Value>) -> Value {
    Value::Puiseux(Arc::new(PuiseuxValue { p, source }))
}
fn pout(p: impl Into<PolynomialSeries>) -> Value {
    let p = p.into();
    let k = Dom::Poly(p.ring().clone());
    let mut coefficient = p.into_coefficient();
    if let Coef::BigPoly(poly) = &mut coefficient
        && poly.terms.keys().any(|monomial| {
            monomial
                .iter()
                .any(|exponent| exponent.sign() == num_bigint::Sign::Minus)
        })
    {
        // The reviewed ordinary-ring Laurent extension exports descending
        // monomials. Make that boundary order explicit now that public dict
        // slots preserve actual insertion order rather than sorting on read.
        let poly = Arc::make_mut(poly);
        poly.terms =
            bela_polys::rings::TermMap::from_ordered(&poly.ring.dom, poly.ordered_terms());
    }
    Value::element(&k, coefficient)
}
enum Ser {
    P(PolynomialSeries),
    U(PuiseuxPoly, Option<Value>),
}
fn ser(ctx: &Ctx<'_>, v: &Value) -> Result<Ser> {
    if let Some(p) = super::puiseux_general14::value(ctx, v)? {
        return Ok(Ser::U(p.p.clone(), p.source.clone()));
    }
    if let Some((_, c)) = crate::elements::element_of(ctx, v)? {
        return Ok(Ser::P(PolynomialSeries::from_coefficient(c).map_err(perr)?));
    }
    Err(Error::Type("expected a polynomial series".into()).into())
}
pub fn poly(ctx: &Ctx<'_>, v: &Value) -> Result<SPoly> {
    if let Some((_, Coef::Poly(p))) = crate::elements::element_of(ctx, v)? {
        return Ok((*p).clone());
    }
    Err(Error::Type("expected a PolyElement".into()).into())
}
pub fn variable<S: Series>(ctx: &Ctx<'_>, p: &S, x: &Value) -> Result<usize> {
    let target = ser(ctx, x)?;
    let found = (0..p.ngens()).find(|&i| match &target {
        Ser::P(x) => {
            x.ring() == p.ring() && *x == PolynomialSeries::from(SPoly::generator(p.ring(), i))
        }
        Ser::U(x, _) => &x.ring == p.ring() && *x == PuiseuxPoly::generator(p.ring(), i),
    });
    found.ok_or_else(|| Error::InvalidArgument("tuple.index(x): x not in tuple".into()).into())
}
fn var(ctx: &Ctx<'_>, s: &Ser, x: &Value) -> Result<usize> {
    match s {
        Ser::P(p) => variable(ctx, p, x),
        Ser::U(p, _) => variable(ctx, p, x),
    }
}
pub fn rational(ctx: &Ctx<'_>, v: &Value) -> Result<Q> {
    if let Value::Bool(b) = v {
        return Ok(Q::from_integer(i64::from(*b)));
    }
    if let Value::Int(i) = v {
        return i
            .to_i64()
            .map(Q::from_integer)
            .ok_or_else(|| Error::InvalidArgument("exponent too large".into()).into());
    }
    let r = match crate::elements::element_of(ctx, v)? {
        Some((_, Coef::Rat(q))) => Some(q),
        Some((_, Coef::Int(n))) => Some(num_rational::BigRational::from_integer(n)),
        _ => {
            let e = ctx.convert(v)?;
            match e.as_number() {
                Some(Number::Integer(_) | Number::Rational(_)) => {
                    e.as_number().and_then(Number::to_big_rational)
                }
                _ => None,
            }
        }
    };
    let r = r.ok_or_else(|| Error::Type("expected a rational exponent".into()))?;
    Ok(Q::new(
        r.numer()
            .to_i64()
            .ok_or_else(|| Error::InvalidArgument("exponent too large".into()))?,
        r.denom()
            .to_i64()
            .ok_or_else(|| Error::InvalidArgument("exponent too large".into()))?,
    ))
}
fn precision(ctx: &Ctx<'_>, v: &Value) -> Result<Q> {
    if let Ok(q) = rational(ctx, v) {
        return Ok(q);
    }
    let n = ctx.host.call_method(v, "__ceil__", vec![], vec![])?;
    rational(ctx, &n)
}
macro_rules! on {
    ($s:expr,|$p:ident|$f:expr) => {
        match $s {
            Ser::P($p) => Ok(pout($f.map_err(perr)?)),
            Ser::U($p, source) => {
                let result = $f.map_err(perr)?;
                let source = if result.ring == $p.ring { source } else { None };
                Ok(uout(result, source))
            }
        }
    };
}
macro_rules! pair {
    ($s:expr,|$p:ident|$f:expr) => {
        match $s {
            Ser::P($p) => {
                let (x, y) = $f.map_err(perr)?;
                Ok(Value::Tuple(vec![pout(x), pout(y)]))
            }
            Ser::U($p, source) => {
                let (x, y) = $f.map_err(perr)?;
                Ok(Value::Tuple(vec![uout(x, source.clone()), uout(y, source)]))
            }
        }
    };
}
macro_rules! op {
    ($id:ident,$name:literal,[$($p:literal),*],$body:expr $(;fast $fast:expr)?)=>{pub static $id:Op=Op::function($name,concat!("sympy.polys.ring_series.",$name),&[$(pos($p,Ty::Any)),*],Ty::Any,$body)$(.fast(crate::series_fast!($fast)))?;};
}
macro_rules! unary {
    ($id:ident,$name:literal,$param:literal,$fun:path) => {
        op!($id, $name, [$param, "x", "prec"], |ctx, a| {
            let s = ser(ctx, &a.value(0))?;
            let i = var(ctx, &s, &a.value(1))?;
            let n = precision(ctx, &a.value(2))?;
            on!(s, |p| $fun(&p, i, n))
        };fast Borrowed::Unary {poly:$fun,puiseux:$fun,precision:true});
    };
}
unary!(LOG, "rs_log", "p", el::rs_log);
unary!(EXP, "rs_exp", "p", el::rs_exp);
unary!(ATAN, "rs_atan", "p", el::rs_atan);
unary!(ATAN_SMALL, "_atan", "p", el::atan_small);
unary!(ASIN, "rs_asin", "p", el::rs_asin);
unary!(ATANH, "rs_atanh", "p", el::rs_atanh);
unary!(ATANH_SMALL, "_atanh", "p", el::atanh_small);
unary!(ASINH, "rs_asinh", "p", el::rs_asinh);
unary!(LAMBERT_W, "rs_LambertW", "p", el::rs_lambert_w);
unary!(TAN, "rs_tan", "p", tr::rs_tan);
unary!(TAN_SMALL, "_tan1", "p", tr::tan1);
unary!(COT, "rs_cot", "p", tr::rs_cot);
unary!(SIN, "rs_sin", "p", tr::rs_sin);
unary!(COS, "rs_cos", "p", tr::rs_cos);
unary!(SINH, "rs_sinh", "p", tr::rs_sinh);
unary!(COSH, "rs_cosh", "p", tr::rs_cosh);
unary!(TANH, "rs_tanh", "p", tr::rs_tanh);
unary!(TANH_SMALL, "_tanh", "p", tr::tanh_small);
unary!(
    INVERSION,
    "rs_series_inversion",
    "p",
    inv::rs_series_inversion
);
unary!(
    INVERSION1,
    "_series_inversion1",
    "p",
    inv::series_inversion1
);
op!(TRUNC, "rs_trunc", ["p1", "x", "prec"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let i = var(ctx, &s, &a.value(1))?;
    let cutoff = a.value(2);
    let integer = match &cutoff {
        Value::Int(n) => Some(n),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(n)) => Some(n),
            _ => None,
        },
        _ => None,
    };
    if let Ser::P(p) = &s
        && let Some(n) = integer.filter(|n| n.to_i64().is_none())
    {
        return Ok(pout(p.trunc_wide_integer(i, &n.to_big())));
    }
    let n = precision(ctx, &cutoff)?;
    on!(s, |p| b::rs_trunc(&p, i, n))
};fast Borrowed::Unary {poly:b::rs_trunc,puiseux:b::rs_trunc,precision:true});
unary!(SQUARE, "rs_square", "p1", b::rs_square);
op!(NEWTON, "rs_newton", ["p", "x", "prec"], |ctx, a| {
    let p = poly(ctx, &a.value(0))?;
    let i = variable(ctx, &p, &a.value(1))?;
    Ok(pout(
        el::rs_newton(&p, i, precision(ctx, &a.value(2))?).map_err(perr)?,
    ))
});
op!(COS_SIN, "rs_cos_sin", ["p", "x", "prec"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let i = var(ctx, &s, &a.value(1))?;
    let n = precision(ctx, &a.value(2))?;
    pair!(s, |p| tr::rs_cos_sin(&p, i, n))
});
op!(COSH_SINH, "rs_cosh_sinh", ["p", "x", "prec"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let i = var(ctx, &s, &a.value(1))?;
    let n = precision(ctx, &a.value(2))?;
    pair!(s, |p| tr::rs_cosh_sinh(&p, i, n))
});
op!(MUL, "rs_mul", ["p1", "p2", "x", "prec"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let t = ser(ctx, &a.value(1))?;
    let i = var(ctx, &s, &a.value(2))?;
    let n = precision(ctx, &a.value(3))?;
    match (s, t) {
        (Ser::P(p), Ser::P(q)) => Ok(pout(b::rs_mul(&p, &q, i, n).map_err(perr)?)),
        (Ser::U(p, source), Ser::U(q, _)) => {
            Ok(uout(b::rs_mul(&p, &q, i, n).map_err(perr)?, source))
        }
        _ => Err(Error::InvalidArgument("p1 and p2 must have the same ring".into()).into()),
    }
};fast Borrowed::Mul);
op!(POW, "rs_pow", ["p1", "n", "x", "prec"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let i = var(ctx, &s, &a.value(2))?;
    let prec = precision(ctx, &a.value(3))?;
    let n = a.value(1);
    if matches!(n, Value::Expr(_)) {
        let n = rational(ctx, &n)?;
        return on!(s, |p| b::rs_pow_rational(&p, n, i, prec));
    }
    let n = ctx.index(&n, "n")?;
    on!(s, |p| b::rs_pow(&p, n, i, prec))
});
op!(
    NTH_ROOT,
    "rs_nth_root",
    ["p", "n", "x", "prec"],
    |ctx, a| {
        let n = ctx.index(&a.value(1), "n")?;
        let s = ser(ctx, &a.value(0))?;
        let i = var(ctx, &s, &a.value(2))?;
        let prec = precision(ctx, &a.value(3))?;
        on!(s, |p| inv::rs_nth_root(&p, n, i, prec))
    }
);
macro_rules! query {
    ($id:ident,$name:literal,$fun:path) => {
        op!($id, $name, ["p", "x"], |ctx, a| {
            let s = ser(ctx, &a.value(0))?;
            let i = var(ctx, &s, &a.value(1))?;
            Ok(Value::Bool(
                match s {
                    Ser::P(p) => $fun(&p, i),
                    Ser::U(p, _) => $fun(&p, i),
                }
                .map_err(perr)?,
            ))
        });
    };
}
query!(IS_PUISEUX, "rs_is_puiseux", b::rs_is_puiseux);
query!(HAS_CONSTANT, "_has_constant_term", b::has_constant_term);
macro_rules! unary2 {
    ($id:ident,$name:literal,$fun:path) => {
        op!($id, $name, ["p", "x"], |ctx, a| {
            let s = ser(ctx, &a.value(0))?;
            let i = var(ctx, &s, &a.value(1))?;
            on!(s, |p| $fun(&p, i))
        };fast Borrowed::Unary {poly:|p,i,_|$fun(p,i),puiseux:|p,i,_|$fun(p,i),precision:false});
    };
}
unary2!(DIFF, "rs_diff", b::rs_diff);
unary2!(INTEGRATE, "rs_integrate", b::rs_integrate);
op!(GET_CONSTANT, "_get_constant_term", ["p", "x"], |ctx, a| {
    let s = ser(ctx, &a.value(0))?;
    let i = var(ctx, &s, &a.value(1))?;
    match s {
        Ser::P(p) => {
            let c = b::get_constant_term(&p, i).map_err(perr)?;
            if c.is_zero() {
                Ok(Value::int(0))
            } else {
                Ok(pout(c))
            }
        }
        Ser::U(p, source) => {
            let c = b::get_constant_term(&p, i).map_err(perr)?;
            if c.is_zero() {
                Ok(Value::int(0))
            } else {
                Ok(uout(c, source))
            }
        }
    }
});
op!(INVERT_MONOMS, "_invert_monoms", ["p1"], |ctx, a| Ok(pout(
    b::invert_monoms(&poly(ctx, &a.value(0))?)
)));
op!(COMPOSE_ADD, "rs_compose_add", ["p1", "p2"], |ctx, a| Ok(
    pout(el::rs_compose_add(&poly(ctx, &a.value(0))?, &poly(ctx, &a.value(1))?).map_err(perr)?)
));
macro_rules! xin {
    ($id:ident,$name:literal,$fun:path) => {
        op!($id, $name, ["p", "i", "n"], |ctx, a| {
            let i = super::dense::usize_arg(ctx, &a.value(1), "i")?;
            let n = rational(ctx, &a.value(2))?;
            on!(ser(ctx, &a.value(0))?, |p| $fun(&p, i, n))
        });
    };
}
xin!(MUL_XIN, "mul_xin", b::mul_xin);
xin!(POW_XIN, "pow_xin", b::pow_xin);
pub static HADAMARD: Op = Op::function(
    "rs_hadamard_exp",
    "sympy.polys.ring_series.rs_hadamard_exp",
    &[
        pos("p1", Ty::Any),
        opt("inverse", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        Ok(pout(
            b::rs_hadamard_exp(&poly(ctx, &a.value(0))?, ctx.truthy(&a.value(1))?).map_err(perr)?,
        ))
    },
);
op!(
    REVERSION,
    "rs_series_reversion",
    ["p", "x", "n", "y"],
    |ctx, a| {
        let n = ctx.index(&a.value(2), "n")?;
        if let Ser::U(p, _) = ser(ctx, &a.value(0))? {
            let i = variable(ctx, &p, &a.value(1))?;
            return Err(if b::rs_is_puiseux(&p, i).map_err(perr)? {
                Error::NotImplemented(String::new())
            } else {
                Error::Type("'PuiseuxPoly' object does not support item assignment".into())
            }
            .into());
        }
        let p = poly(ctx, &a.value(0))?;
        let i = variable(ctx, &p, &a.value(1))?;
        let j = variable(ctx, &p, &a.value(3))?;
        Ok(pout(inv::rs_series_reversion(&p, i, n, j).map_err(perr)?))
    }
);
op!(SUBS, "rs_subs", ["p", "rules", "x", "prec"], |ctx, a| {
    if let Ser::U(..) = ser(ctx, &a.value(0))? {
        return Err(
            Error::Type("'PuiseuxPoly' object does not support item assignment".into()).into(),
        );
    }
    let p = poly(ctx, &a.value(0))?;
    let i = variable(ctx, &p, &a.value(2))?;
    let rules = a.value(1);
    let rules = match &rules {
        Value::Dict(xs) => xs.clone(),
        v => match ctx.host.items(v)? {
            Some(crate::Items::Mapping(xs)) => xs,
            _ => return Err(Error::Type("expected a dict".into()).into()),
        },
    };
    let rules = rules
        .iter()
        .map(|(k, v)| Ok((variable(ctx, &p, k)?, poly(ctx, v)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(pout(
        b::rs_subs(&p, &rules, i, precision(ctx, &a.value(3))?).map_err(perr)?,
    ))
});
pub static FROM_LIST: Op = Op::function(
    "rs_series_from_list",
    "sympy.polys.ring_series.rs_series_from_list",
    &[
        pos("p", Ty::Any),
        pos("c", Ty::Any),
        pos("x", Ty::Any),
        pos("prec", Ty::Any),
        opt("concur", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    |ctx, a| {
        let concur = ctx.index(&a.value(4), "concur")?;
        let s = ser(ctx, &a.value(0))?;
        let i = var(ctx, &s, &a.value(2))?;
        let n = precision(ctx, &a.value(3))?;
        let cs = seq(ctx, &a.value(1))?;
        match s {
            Ser::P(p) => {
                let cs = cs
                    .iter()
                    .map(|c| match crate::elements::element_of(ctx, c)? {
                        Some((_, c @ (Coef::Poly(_) | Coef::BigPoly(_)))) => {
                            PolynomialSeries::from_coefficient(c).map_err(perr)
                        }
                        _ => Ok(p.ground(coef_in(ctx, c, &p.ring().dom)?)),
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(pout(
                    b::rs_series_from_list(&p, &cs, i, n, concur != 0).map_err(perr)?,
                ))
            }
            Ser::U(p, source) => {
                let cs = cs
                    .iter()
                    .map(|c| match super::puiseux_general14::value(ctx, c)? {
                        Some(c) => Ok(c.p.clone()),
                        None => Ok(p.ground(coef_in(ctx, c, &p.ring.dom)?)),
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(uout(
                    b::rs_series_from_list(&p, &cs, i, n, concur != 0).map_err(perr)?,
                    source,
                ))
            }
        }
    },
);

fn function(name: &str) -> Result<el::SeriesFn> {
    Ok(match name {
        "rs_tan" => tr::rs_tan,
        "_tan1" => tr::tan1,
        "rs_tanh" => tr::rs_tanh,
        "_tanh" => tr::tanh_small,
        "rs_sin" => tr::rs_sin,
        "rs_cos" => tr::rs_cos,
        "rs_exp" => el::rs_exp,
        "rs_log" => el::rs_log,
        "rs_atan" => el::rs_atan,
        "_atan" => el::atan_small,
        _ => return Err(Error::NotImplemented(format!("rs_fun with {name}")).into()),
    })
}
pub static FUN: Op = Op::function(
    "rs_fun",
    "sympy.polys.ring_series.rs_fun",
    &[
        pos("p", Ty::Any),
        pos("f", Ty::Any),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let s = ser(ctx, &a.value(0))?;
        let f = a.value(1);
        let name = match ctx.string_value(&f) {
            Some(s) => s,
            None => ctx.host.to_str(&ctx.host.get_attr(&f, "__name__")?)?,
        };
        let f = function(&name)?;
        let n = a.varargs.len();
        if n < 2 {
            return Err(Error::Index("tuple index out of range".into()).into());
        }
        let i = var(ctx, &s, &a.varargs[n - 2])?;
        let prec = precision(ctx, &a.varargs[n - 1])?;
        on!(s, |p| el::rs_fun(&p, f, i, prec))
    },
)
.fast(crate::series_fast!(Borrowed::Fun));

/// Borrowed codecs only change representation access: these are the exact
/// engine functions used by the ordinary table kernels above.
#[derive(Clone, Copy)]
pub enum Borrowed {
    Unary {
        poly: fn(&SPoly, usize, Q) -> bela_polys::domain::PResult<SPoly>,
        puiseux: fn(&PuiseuxPoly, usize, Q) -> bela_polys::domain::PResult<PuiseuxPoly>,
        precision: bool,
    },
    Mul,
    Fun,
    View(TermView),
}
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
pub enum TermView {
    TO_DICT,
    MONOMS,
    TERMS,
    ITERMONOMS,
    ITERTERMS,
    AS_EXPR,
}
/// Slots to decode when the positional shortcut applies. The operation, not
/// the adapter, determines which slots can be read.
#[derive(Clone, Copy)]
pub enum BorrowedSlots {
    Arithmetic { variable: usize, precision: Option<usize> },
    View(TermView),
}

macro_rules! compute_borrowed {
    ($method:ident, $poly:ty, $unary:ident) => {
        #[inline]
        pub fn $method<P: std::ops::Deref<Target = $poly>>(
            self,
            p: &$poly,
            x: &$poly,
            n: Q,
            other: impl FnOnce() -> Option<P>,
            name: impl FnOnce() -> Option<String>,
        ) -> Option<$poly> {
            let i = variable_ref(p.ring(), x).ok()?;
            match self {
                Self::Unary { $unary, .. } => $unary(p, i, n).ok(),
                Self::Mul => b::rs_mul(p, &*other()?, i, n).ok(),
                Self::Fun => borrowed_fun(p, &name()?, i, n).ok(),
                Self::View(_) => None,
            }
        }
    };
}

impl Borrowed {
    #[inline]
    pub fn slots(self, arity: usize) -> Option<BorrowedSlots> {
        match self {
            Self::Unary { precision, .. } if arity == if precision { 3 } else { 2 } => {
                Some(BorrowedSlots::Arithmetic { variable: 1, precision: precision.then_some(2) })
            }
            Self::Mul | Self::Fun if arity == 4 => {
                Some(BorrowedSlots::Arithmetic { variable: 2, precision: Some(3) })
            }
            Self::View(kind) if arity == 1 => Some(BorrowedSlots::View(kind)),
            _ => None,
        }
    }

    compute_borrowed!(compute_poly, SPoly, poly);
    compute_borrowed!(compute_puiseux, PuiseuxPoly, puiseux);
}

/// Generator selection is shared even when an adapter can borrow storage.
fn variable_ref<S: Series + PartialEq>(r: &Arc<bela_polys::rings::PolyRing>, x: &S) -> Result<usize> {
    if r == x.ring()
        && let Some(i) = (0..r.ngens()).find(|&i| *x == x.generator(i))
    {
        return Ok(i);
    }
    Err(Error::InvalidArgument("tuple.index(x): x not in tuple".into()).into())
}
fn borrowed_fun<S: Series>(p: &S, name: &str, i: usize, n: Q) -> Result<S> {
    el::rs_fun(p, function(name)?, i, n).map_err(perr)
}

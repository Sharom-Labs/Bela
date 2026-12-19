//! SymPy's dense polynomial functions (`sympy.polys.densearith`,
//! `densetools`): polynomials as nested lists of domain elements, a
//! level `u` and a domain `K`. Each operation converts its lists to
//! `bela-polys` polynomials over `K`, runs the engine's function, and
//! returns the result as lists of elements.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[path = "arith.rs"]
pub mod arith;
#[path = "basic/mod.rs"]
pub mod basic;
mod composition;
#[path = "euclid.rs"]
pub mod euclid;
mod factor_entry;
mod hensel;
#[path = "mirror.rs"]
pub mod mirror;
mod primitive_source;
pub mod reversion;
#[path = "roots.rs"]
pub mod roots;
#[path = "sqf.rs"]
pub mod sqf;
#[path = "tools.rs"]
pub mod tools;

use num_bigint::BigInt;
use bela_core::Error;
use bela_polys::densebasic::{Dmp, NINF};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};

use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::value::Value;

/// An operation: `dfn!(STATIC, "module", name(f: dup[K], n: usize, K: dom)
/// => body)`. The argument kinds name the domain (and level) they are
/// converted with: `dom` (a domain), `dup[K]`, `dmp[u, K]`, `coef[K]`,
/// `term[u, K]` (a coefficient of `x_0`: a `dmp` in `u` variables, a
/// ground element for `u == 0`), `dups[K]`, `dmps[u, K]`, `coefs[K]`,
/// `obj` and `opt` (the value as is) and the plain `usize`, `i64` and
/// `bool`. The plain arguments are read first (as the binding's
/// signature did), then the domains, then the polynomials in order.
///
/// An optional `; small(f: dup, c: coef) => body` is the word-sized path
/// over `ZZ` (`bela_polys::densesmall`): taken after the domains are read
/// when the domain is `ZZ` and the named arguments are lists of (or are)
/// exact ints that fit an `i64` (`dup` a `Vec<i64>`, `coef` an `i64`);
/// its body gives `Some(result)`, or `None` (an overflow) to run the
/// general body. No big integer is allocated per coefficient.
///
/// An optional `; host => body` (before `small`) is the host-coefficient
/// path ([`mirror`]): a body giving `Some(result)` for the inputs SymPy's
/// Python code treats object by object (a `bool` coefficient, an `int`
/// over `QQ`, a tuple), else None.
///
/// An optional last `; fast LC` declares the adapter shortcut
/// [`Fast::Dense`](crate::op::Fast::Dense) of that [`DenseFast`](crate::op::DenseFast).
#[doc(hidden)]
#[macro_export]
macro_rules! dfn {
    ($stat:ident, $module:literal, $ctx:ident,
     $name:ident ( $($arg:ident : $kind:ident $([$($p:ident),*])? $(= $def:tt)?),* ) => $body:expr
     $(; host => $hbody:expr)?
     $(; small ( $($s:ident : $sk:ident),* ) => $sbody:expr)?
     $(; fast $fast:ident)?) => {
        pub static $stat: $crate::op::Op = $crate::op::Op::function(
            stringify!($name),
            concat!("sympy.polys.", $module, ".", stringify!($name)),
            &[$(dfn!(@param $arg $(= $def)?)),*],
            $crate::op::Ty::Any,
            {
                #[allow(non_snake_case, unused_variables, unused_mut, unused_assignments)]
                fn kernel(
                    $ctx: &$crate::context::Ctx<'_>,
                    a: &$crate::bind::Args,
                ) -> $crate::error::Result<$crate::value::Value> {
                    let mut _i = 0usize;
                    let mut _out: Option<bela_polys::domain::Dom> = None;
                    $( let $arg = $crate::ops::polys::dense::arg(a, _i); _i += 1; )*
                    $( dfn!(@plain $ctx $arg $kind); )*
                    $( dfn!(@pre $ctx _out $arg $kind); )*
                    $(
                        if let Some(r) = $hbody {
                            return r;
                        }
                    )?
                    $(
                        if matches!(_out, Some(bela_polys::domain::Dom::ZZ))
                            && let Some(r) = (|| {
                                $( let $s = dfn!(@small $s $sk)?; )*
                                $sbody
                            })()
                        {
                            return $crate::ops::polys::dense::IntoVal::val(r, $ctx, _out.as_ref());
                        }
                    )?
                    $( dfn!(@post $ctx $arg $kind $([$($p),*])?); )*
                    $crate::ops::polys::dense::IntoVal::val($body, $ctx, _out.as_ref())
                }
                kernel
            },
        )$(.fast($crate::op::Fast::Dense($crate::op::DenseFast::$fast)))?;
    };
    (@param $arg:ident) => { $crate::op::pos(stringify!($arg), $crate::op::Ty::Any) };
    (@param $arg:ident = None) => {
        $crate::op::opt(stringify!($arg), $crate::op::Ty::Any, $crate::op::Lit::None)
    };
    (@param $arg:ident = false) => {
        $crate::op::opt(stringify!($arg), $crate::op::Ty::Any, $crate::op::Lit::Bool(false))
    };
    (@param $arg:ident = true) => {
        $crate::op::opt(stringify!($arg), $crate::op::Ty::Any, $crate::op::Lit::Bool(true))
    };
    (@param $arg:ident = $n:literal) => {
        $crate::op::opt(stringify!($arg), $crate::op::Ty::Any, $crate::op::Lit::Int($n))
    };
    (@small $a:ident dup) => { $crate::ops::polys::dense::small_dup(&$a) };
    (@small $a:ident coef) => { $crate::ops::polys::dense::small_int(&$a) };
    (@plain $ctx:ident $a:ident usize) => {
        let $a = $crate::ops::polys::dense::usize_arg($ctx, &$a, stringify!($a))?;
    };
    (@plain $ctx:ident $a:ident i64) => { let $a = $ctx.index(&$a, stringify!($a))?; };
    (@plain $ctx:ident $a:ident bool) => { let $a = $ctx.truthy(&$a)?; };
    (@plain $ctx:ident $a:ident opt) => {
        let $a: Option<$crate::value::Value> = if $a.is_none() { None } else { Some($a.into_owned()) };
    };
    (@plain $ctx:ident $a:ident $k:ident) => {};
    (@pre $ctx:ident $out:ident $a:ident dom) => {
        let $a = $crate::ops::polys::domains::dom($ctx, &$a)?;
        $out = Some($a.clone());
    };
    (@pre $ctx:ident $out:ident $a:ident $k:ident) => {};
    (@post $ctx:ident $a:ident dup [$K:ident]) => {
        let $a = $crate::ops::polys::dense::dup_in($ctx, &$a, &$K)?;
    };
    (@post $ctx:ident $a:ident dmp [$u:ident, $K:ident]) => {
        let $a = $crate::ops::polys::dense::dmp_in($ctx, &$a, $u, &$K)?;
    };
    (@post $ctx:ident $a:ident dups [$K:ident]) => {
        let $a = $crate::ops::polys::dense::map_items($ctx, &$a, |f| {
            $crate::ops::polys::dense::dup_in($ctx, f, &$K)
        })?;
    };
    (@post $ctx:ident $a:ident dmps [$u:ident, $K:ident]) => {
        let $a = $crate::ops::polys::dense::map_items($ctx, &$a, |f| {
            $crate::ops::polys::dense::dmp_in($ctx, f, $u, &$K)
        })?;
    };
    (@post $ctx:ident $a:ident coef [$K:ident]) => {
        let $a = $crate::ops::polys::dense::coef_in($ctx, &$a, &$K)?;
    };
    (@post $ctx:ident $a:ident coefs [$K:ident]) => {
        let $a = $crate::ops::polys::dense::coefs_in($ctx, &$a, &$K)?;
    };
    (@post $ctx:ident $a:ident term [$u:ident, $K:ident]) => {
        let $a = if $u == 0 {
            bela_polys::densebasic::Dmp::L(vec![$crate::ops::polys::dense::coef_in(
                $ctx, &$a, &$K,
            )?])
        } else {
            $crate::ops::polys::dense::dmp_in($ctx, &$a, $u - 1, &$K)?
        };
    };
    (@post $ctx:ident $a:ident $k:ident) => {};
}
pub(crate) use dfn;

/// Argument `i`: borrowed as given (a polynomial's nested lists are not
/// copied), or its default.
#[inline(always)]
pub fn arg(a: &crate::bind::Args, i: usize) -> std::borrow::Cow<'_, Value> {
    match a.given(i) {
        Some(v) => std::borrow::Cow::Borrowed(v),
        None => std::borrow::Cow::Owned(a.value(i)),
    }
}

/// A `usize` argument as the binding read it (`__index__`, a negative
/// value refused).
#[inline(always)]
pub fn usize_arg(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<usize> {
    let i = ctx.index(v, name)?;
    usize::try_from(i).map_err(|_| {
        NativeError::Core(Error::Overflow(
            "can't convert negative int to unsigned".into(),
        ))
    })
}

/// The items of a list or tuple (the dense functions' polynomials).
pub fn map_items<T>(
    ctx: &Ctx<'_>,
    v: &Value,
    mut f: impl FnMut(&Value) -> Result<T>,
) -> Result<Vec<T>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(f(x)?);
            }
            Ok(out)
        }
        v if ctx.host.instance_of(v, &Value::Class("list".into()))?
            || ctx.host.instance_of(v, &Value::Class("tuple".into()))? =>
        {
            crate::object::iter::items(ctx, v)?
                .iter()
                .map(&mut f)
                .collect()
        }
        v => Err(NativeError::Core(Error::Type(format!(
            "expected a list of coefficients, got {}",
            ctx.host.repr(v)?
        )))),
    }
}

/// A list or tuple of exact ints that fit an `i64` (the word-sized path).
pub fn small_dup(v: &Value) -> Option<Words> {
    let (Value::List(xs) | Value::Tuple(xs)) = v else {
        return None;
    };
    if xs.len() <= INLINE {
        let mut a = [0; INLINE];
        for (slot, x) in a.iter_mut().zip(xs) {
            *slot = small_int(x)?;
        }
        return Some(Words::Inline(a, xs.len()));
    }
    let mut out = Vec::with_capacity(xs.len());
    for x in xs {
        out.push(small_int(x)?);
    }
    Some(Words::Heap(out))
}

pub const INLINE: usize = 16;

/// The coefficients of a word-sized polynomial: inline when short (no
/// allocation), else on the heap.
pub enum Words {
    Inline([i64; INLINE], usize),
    Heap(Vec<i64>),
}

impl std::ops::Deref for Words {
    type Target = [i64];
    fn deref(&self) -> &[i64] {
        match self {
            Words::Inline(a, n) => &a[..*n],
            Words::Heap(v) => v,
        }
    }
}

/// An exact int that fits an `i64`.
pub fn small_int(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => i.to_i64(),
        _ => None,
    }
}

/// An element of `K` given as a value: `K.convert(a)`, a Python `int`
/// taken as it is for `ZZ`.
pub fn coef_in(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Coef> {
    if let (Value::Int(n), Dom::ZZ) = (v, k) {
        return Ok(Coef::Int(n.to_big()));
    }
    if let (Value::Bool(b), Dom::ZZ) = (v, k) {
        return Ok(Coef::Int(BigInt::from(u8::from(*b))));
    }
    // A host element of `K`'s type (an `ANP` of the field's modulus) as
    // the host reads it.
    if let Value::Foreign(_) = v
        && let Some(c) = ctx.host.domain_element_in(v, k)?
    {
        return Ok(c);
    }
    elements::convert(ctx, v, k)
}

pub fn coefs_in(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<Coef>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => xs.iter().map(|c| coef_in(ctx, c, k)).collect(),
        v => {
            let xs = ctx.host.iter_items(v, false)?.ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                )))
            })?;
            xs.iter().map(|c| coef_in(ctx, c, k)).collect()
        }
    }
}

/// A univariate polynomial over `k`.
pub fn dup_in(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<Coef>> {
    map_items(ctx, v, |c| coef_in(ctx, c, k))
}

/// A polynomial in `u + 1` variables over `k`. A coefficient where a
/// polynomial is due (SymPy's functions never look at it when the degrees
/// decide the result) stands for itself.
pub fn dmp_in(ctx: &Ctx<'_>, v: &Value, u: usize, k: &Dom) -> Result<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_in(ctx, v, k)?));
    }
    Ok(Dmp::N(map_items(ctx, v, |c| match c {
        Value::List(_) | Value::Tuple(_) => dmp_in(ctx, c, u - 1, k),
        c => Ok(bela_polys::densebasic::dmp_ground(
            &coef_in(ctx, c, k)?,
            u - 1,
        )),
    })?))
}

/// The domain an element is of when nothing says otherwise.
pub fn natural_dom(ctx: &Ctx<'_>, c: &Coef) -> Option<Dom> {
    Some(match c {
        Coef::Int(_) => Dom::ZZ,
        Coef::Rat(_) => Dom::QQ,
        Coef::GInt(_) => Dom::ZZ_I,
        Coef::GRat(_) => Dom::QQ_I,
        Coef::Real(_, p) => Dom::RR(*p),
        Coef::Cplx(_, p) => Dom::CC(*p),
        Coef::Ex(_) => ctx.core.domain_ex(),
        Coef::Poly(p) => Dom::Poly(p.ring.clone()),
        Coef::Frac(f) => Dom::Frac(f.ring.clone()),
        Coef::BigPoly(p) => Dom::Poly(p.ring.clone()),
        Coef::BigFrac(f) => Dom::Frac(f.ring.clone()),
        Coef::Mod(_) | Coef::Alg(_) | Coef::FinExt(_) | Coef::Quot(_) => return None,
    })
}

/// The value of a result element: of the call's domain for the elements
/// that don't carry theirs, else of the element's own.
pub fn coef_val(ctx: &Ctx<'_>, c: Coef, out: Option<&Dom>) -> Result<Value> {
    let k = match (out, natural_dom(ctx, &c)) {
        (Some(k), _) if matches!(c, Coef::Mod(_) | Coef::Alg(_) | Coef::FinExt(_)) => k.clone(),
        (_, Some(k)) => k,
        (Some(k), None) => k.clone(),
        (None, None) => {
            return Err(NativeError::Core(Error::Type(
                "an element of a finite or algebraic field needs its domain".into(),
            )));
        }
    };
    Ok(Value::element(&k, c))
}

/// A dense function's result as a value.
pub trait IntoVal: Sized {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value>;
}

impl IntoVal for Value {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(self)
    }
}

impl IntoVal for Coef {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        coef_val(ctx, self, out)
    }
}

impl IntoVal for Dmp {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Dmp::L(v) => v.val(ctx, out),
            Dmp::N(v) => v.val(ctx, out),
        }
    }
}

impl<T: IntoVal> IntoVal for Vec<T> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        let mut items = Vec::with_capacity(self.len());
        for x in self {
            items.push(x.val(ctx, out)?);
        }
        Ok(Value::List(items))
    }
}

/// A Python `tuple` of the items.
pub struct Tup<T>(pub Vec<T>);

impl<T: IntoVal> IntoVal for Tup<T> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        let mut items = Vec::with_capacity(self.0.len());
        for x in self.0 {
            items.push(x.val(ctx, out)?);
        }
        Ok(Value::Tuple(items))
    }
}

impl IntoVal for Dom {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(Value::Domain(self))
    }
}

/// A degree: an `int`, or `ninf` (`float('-inf')`) for the zero polynomial.
pub struct Deg(pub i64);

impl IntoVal for Deg {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        if self.0 == NINF {
            return Ok(Value::Float(f64::NEG_INFINITY));
        }
        Ok(Value::int(self.0))
    }
}

impl IntoVal for bool {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(Value::Bool(self))
    }
}

macro_rules! into_int {
    ($($t:ty),*) => {$(
        impl IntoVal for $t {
            fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
                // A machine word stays inline (no big-integer allocation).
                Ok(match i64::try_from(self) {
                    Ok(i) => Value::int(i),
                    Err(_) => Value::Int(bela_core::Integer::from(BigInt::from(self))),
                })
            }
        }
    )*};
}

into_int!(usize, u64, i64);

impl IntoVal for BigInt {
    fn val(self, _: &Ctx<'_>, _: Option<&Dom>) -> Result<Value> {
        Ok(Value::Int(bela_core::Integer::from(self)))
    }
}

macro_rules! into_tuple {
    ($($n:ident),*) => {
        #[allow(non_snake_case)]
        impl<$($n: IntoVal),*> IntoVal for ($($n,)*) {
            fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
                let ($($n,)*) = self;
                Ok(Value::Tuple(vec![$($n.val(ctx, out)?),*]))
            }
        }
    };
}

into_tuple!(A, B);
into_tuple!(A, B, C);
into_tuple!(A, B, C, D);

impl<T: IntoVal> IntoVal for PResult<T> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        self.map_err(perr)?.val(ctx, out)
    }
}

impl<T: IntoVal> IntoVal for Result<T> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        self?.val(ctx, out)
    }
}

impl<T: IntoVal> IntoVal for Option<T> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Some(x) => x.val(ctx, out),
            None => Ok(Value::None),
        }
    }
}

/// A polynomial in `u + 1` variables whose `u == 0` form is a ground
/// element (`dmp_eval`, ...).
pub enum Lower {
    Ground(Coef),
    Poly(Dmp),
}

impl IntoVal for Lower {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Lower::Ground(c) => c.val(ctx, out),
            Lower::Poly(p) => p.val(ctx, out),
        }
    }
}

pub fn poly_error(cls: &str, msg: String) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("{cls}: {msg}")))
}

/// A `bela-polys` error of a dense function as SymPy's exception (the
/// binding's mapping: `densearith`'s `ZeroDivisionError("polynomial
/// division")`, the `polyerrors` classes with the error's message).
pub fn perr(e: PolyError) -> NativeError {
    let msg = e.to_string();
    match e {
        PolyError::ExactQuotientFailed => poly_error("ExactQuotientFailed", msg),
        PolyError::NotInvertible => poly_error("NotInvertible", msg),
        PolyError::NotReversible => poly_error("NotReversible", msg),
        PolyError::Domain(_) => poly_error("DomainError", msg),
        PolyError::ZeroDivision => {
            NativeError::Core(Error::ZeroDivision("polynomial division".into()))
        }
        PolyError::PolynomialDivisionFailed => poly_error("PolynomialDivisionFailed", msg),
        PolyError::HeuristicGCDFailed => poly_error("HeuristicGCDFailed", msg),
        PolyError::EvaluationFailed => poly_error("EvaluationFailed", msg),
        PolyError::ExtraneousFactors => poly_error("ExtraneousFactors", msg),
        PolyError::Other(m) => {
            for (prefix, err) in [
                ("KeyError: ", Error::Key as fn(String) -> Error),
                ("IndexError: ", Error::Index),
                ("AttributeError: ", Error::Attribute),
                ("AssertionError: ", Error::Assertion),
                ("RecursionError: ", Error::Recursion),
            ] {
                if let Some(k) = m.strip_prefix(prefix) {
                    return NativeError::Core(err(k.to_string()));
                }
            }
            if let Some(k) = m.strip_prefix("PoleError: ") {
                return poly_error("PoleError", k.to_string());
            }
            NativeError::Core(Error::Polynomial(m))
        }
        e => super::domains::perr(e),
    }
}

/// `sstr(v)` of a dense value (lists of elements).
pub fn sstr(v: &Value) -> Result<String> {
    Ok(match v {
        Value::List(xs) => format!(
            "[{}]",
            xs.iter().map(sstr).collect::<Result<Vec<_>>>()?.join(", ")
        ),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            elements::sstr(&e.dom, &e.coef)?
        }
        v => v.py_str()?,
    })
}

/// SymPy's `ExactQuotientFailed(f, g[, K])` message: `g does not divide f`.
pub fn exact_quotient_failed(
    ctx: &Ctx<'_>,
    f: Value,
    g: Value,
    k: Option<&Dom>,
) -> Result<NativeError> {
    let _ = ctx;
    let (f, g) = (sstr(&f)?, sstr(&g)?);
    let msg = match k {
        Some(k) => format!("{g} does not divide {f} in {}", k.name()),
        None => format!("{g} does not divide {f}"),
    };
    Ok(poly_error("ExactQuotientFailed", msg))
}

/// The error of `dmp_exquo(f, g)`: `ExactQuotientFailed(f, g)`; others
/// as [`perr`].
pub fn dense_quotient_err(ctx: &Ctx<'_>, f: &Dmp, g: &Dmp, k: &Dom, e: PolyError) -> NativeError {
    if !matches!(e, PolyError::ExactQuotientFailed) {
        return perr(e);
    }
    let made = (|| {
        let f = f.clone().val(ctx, Some(k))?;
        let g = g.clone().val(ctx, Some(k))?;
        exact_quotient_failed(ctx, f, g, None)
    })();
    made.unwrap_or_else(|e| e)
}

/// The error of `dmp_exquo_ground(f, c)`: `K.exquo(cf, c)`'s
/// `ExactQuotientFailed(cf, c, K)` for the first coefficient `cf` that `c`
/// doesn't divide; others as [`perr`].
pub fn ground_quotient_err(ctx: &Ctx<'_>, f: &Dmp, c: &Coef, k: &Dom, e: PolyError) -> NativeError {
    fn first<'a>(f: &'a Dmp, c: &Coef, k: &Dom) -> Option<&'a Coef> {
        match f {
            Dmp::L(v) => v
                .iter()
                .find(|cf| matches!(k.exquo(cf, c), Err(PolyError::ExactQuotientFailed))),
            Dmp::N(v) => v.iter().find_map(|g| first(g, c, k)),
        }
    }
    let Some(cf) = first(f, c, k).filter(|_| matches!(e, PolyError::ExactQuotientFailed)) else {
        return perr(e);
    };
    let made = exact_quotient_failed(
        ctx,
        Value::element(k, cf.clone()),
        Value::element(k, c.clone()),
        Some(k),
    );
    made.unwrap_or_else(|e| e)
}

/// One of two result shapes (`dup_resultant(includePRS=...)`).
pub enum Either<A, B> {
    A(A),
    B(B),
}

impl<A: IntoVal, B: IntoVal> IntoVal for Either<A, B> {
    fn val(self, ctx: &Ctx<'_>, out: Option<&Dom>) -> Result<Value> {
        match self {
            Either::A(a) => a.val(ctx, out),
            Either::B(b) => b.val(ctx, out),
        }
    }
}

/// SymPy's `MultivariatePolynomialError("multivariate polynomial")` of the
/// `dmp_` functions that only take univariate polynomials.
pub fn univariate(u: usize) -> Result<()> {
    if u == 0 {
        Ok(())
    } else {
        Err(poly_error(
            "MultivariatePolynomialError",
            "multivariate polynomial".into(),
        ))
    }
}

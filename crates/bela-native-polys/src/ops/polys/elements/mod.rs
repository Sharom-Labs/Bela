//! The domains' element methods (`sympy.polys.domains.domain.Domain`):
//! conversions (`convert`, `convert_from`, `of_type`, `from_sympy`,
//! `to_sympy`, `map`, `evalf`), predicates and the element arithmetic.
//! Elements are [`Value::Elem`] values (a host's element objects are read
//! through [`Host::domain_element`](crate::Host::domain_element)); each
//! method reads its arguments as elements of the receiver domain, as the
//! binding's domain methods did.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::cmp::Ordering;

use bela_core::Error;
use bela_polys::domain::{Coef, Dom, PolyError};
use num_bigint::BigInt;
use num_traits::{Signed as _, Zero as _};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::elements::{self, coercion_failed};
use crate::error::{NativeError, Result};
use crate::op::{Fast, Kernel, Lit, Op, Param, Ty, opt, pos, varkw};
use crate::value::Value;

use super::domains::{dom, perr};

#[path = "operators.rs"]
pub mod operators;
use operators::Arith;

const fn method(
    class: &'static str,
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, class, params, Ty::Any, k)
}

/// `Domain.<name>` statics.
macro_rules! domain_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = method(
            "Domain",
            concat!("Domain.", $name),
            concat!("sympy.polys.domains.domain.Domain.", $name),
            $params,
            $kernel,
        );
    };
}

/// The same method under a subclass that defines it in SymPy
/// (`IntegerRing.from_sympy`): `alias!(STAT, BASE, "module", "Class",
/// "name")`.
macro_rules! alias {
    ($stat:ident, $base:expr, $module:literal, $class:literal, $name:literal) => {
        pub static $stat: Op = Op::alias(
            &$base,
            concat!($class, ".", $name),
            concat!("sympy.polys.domains.", $module, ".", $class, ".", $name),
            $class,
        );
    };
}

/// `Domain.<name>` statics with an adapter shortcut (see [`Fast`]).
macro_rules! fast_domain_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:expr, $fast:expr) => {
        pub static $stat: Op = method(
            "Domain",
            concat!("Domain.", $name),
            concat!("sympy.polys.domains.domain.Domain.", $name),
            $params,
            $kernel,
        )
        .fast($fast);
    };
}

const SELF: Param = pos("self", Ty::Any);
const A: &[Param] = &[SELF, pos("a", Ty::Any)];
const AB: &[Param] = &[SELF, pos("a", Ty::Any), pos("b", Ty::Any)];

fast_domain_method!(
    CONVERT,
    "convert",
    &[
        SELF,
        pos("element", Ty::Any),
        opt("base", Ty::Any, Lit::None)
    ],
    convert,
    Fast::DomConvert
);
domain_method!(
    CONVERT_FROM,
    "convert_from",
    &[SELF, pos("element", Ty::Any), pos("base", Ty::Any)],
    convert_from
);
domain_method!(
    OF_TYPE,
    "of_type",
    &[SELF, pos("element", Ty::Any)],
    of_type
);
domain_method!(FROM_SYMPY, "from_sympy", A, from_sympy);
domain_method!(TO_SYMPY, "to_sympy", A, to_sympy);
domain_method!(MAP, "map", &[SELF, pos("seq", Ty::Any)], map);
domain_method!(
    EVALF,
    "evalf",
    &[
        SELF,
        pos("a", Ty::Any),
        opt("prec", Ty::Any, Lit::None),
        varkw("options")
    ],
    evalf
);
domain_method!(IS_ZERO, "is_zero", A, is_zero);
domain_method!(IS_ONE, "is_one", A, is_one);
domain_method!(IS_POSITIVE, "is_positive", A, is_positive);
domain_method!(IS_NEGATIVE, "is_negative", A, is_negative);
domain_method!(IS_NONPOSITIVE, "is_nonpositive", A, is_nonpositive);
domain_method!(IS_NONNEGATIVE, "is_nonnegative", A, is_nonnegative);
domain_method!(CANONICAL_UNIT, "canonical_unit", A, canonical_unit);
domain_method!(NEG, "neg", A, neg);
domain_method!(POS, "pos", A, pos_);
domain_method!(NUMER, "numer", A, numer);
domain_method!(DENOM, "denom", A, denom);
fast_domain_method!(ADD, "add", AB, add, Fast::DomBinary(Arith::Add));
fast_domain_method!(SUB, "sub", AB, sub, Fast::DomBinary(Arith::Sub));
fast_domain_method!(MUL, "mul", AB, mul, Fast::DomBinary(Arith::Mul));
domain_method!(GCD, "gcd", AB, gcd);
domain_method!(LCM, "lcm", AB, lcm);
domain_method!(QUO, "quo", AB, quo);
domain_method!(REM, "rem", AB, rem);
domain_method!(DIV, "div", AB, div);
domain_method!(EXQUO, "exquo", AB, exquo);
domain_method!(COFACTORS, "cofactors", AB, cofactors);
domain_method!(SUM, "sum", &[SELF, pos("args", Ty::Any)], sum);
domain_method!(CHARACTERISTIC, "characteristic", &[SELF], characteristic);
domain_method!(REAL, "real", A, real);
domain_method!(IMAG, "imag", A, imag);

/// The receiver domain.
fn this(ctx: &Ctx<'_>, a: &Args) -> Result<Dom> {
    dom(ctx, &a.value(0))
}

fn out(d: &Dom, c: Coef) -> Value {
    Value::element(d, c)
}

/// `K.convert(element, base=None)`.
fn convert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    let base = a.value(2);
    if !base.is_none() {
        if elements::not_a_coeff(ctx, &v) {
            return Err(coercion_failed(format!(
                "{} is not in any domain",
                ctx.host.to_str(&v)?
            )));
        }
        let k0 = dom(ctx, &base)?;
        return Ok(out(&k, elements::convert_from(ctx, &v, &k, &k0)?));
    }
    // `of_type`: an algebraic field takes any `ANP` as it is.
    if let Dom::Alg(_) = k {
        if ctx.host.anp_value(&v)?.is_some()
            || matches!(elements::element_of(ctx, &v)?, Some((Dom::Alg(_), _)))
        {
            return Ok(v);
        }
    }
    Ok(out(&k, elements::convert(ctx, &v, &k)?))
}

/// `K.convert_from(element, base)`.
fn convert_from(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let k0 = dom(ctx, &a.value(2))?;
    Ok(out(&k, elements::convert_from(ctx, &a.value(1), &k, &k0)?))
}

/// `K.of_type(element)`.
fn of_type(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    Ok(Value::Bool(elements::of_type(ctx, &k, &a.value(1))?))
}

/// `K.from_sympy(a)`.
fn from_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    let coefficient = elements::from_sympy_value(ctx, &v, &k)?;
    if !ctx.host.exports_containers()
        && let Some(owner) =
            crate::ops::oldring_call22::old_fraction_value(ctx, &a.value(0), &k, &coefficient)?
    {
        return Ok(owner);
    }
    Ok(out(&k, coefficient))
}

/// `K.to_sympy(a)`.
fn to_sympy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    if k == Dom::QQ {
        return qq_to_sympy(ctx, &v);
    }
    match elements::elem(ctx, &v, &k) {
        Ok(c) => Ok(Value::Expr(ctx.core.domain_to_sympy(&c, &k))),
        // SymPy's `Integer(int(a))` for what isn't an element.
        r => match k {
            Dom::ZZ => Ok(Value::Expr(ctx.core.integer(py_int(ctx, &v)?))),
            _ => r.map(|c| Value::Expr(ctx.core.domain_to_sympy(&c, &k))),
        },
    }
}

/// Python's `int(v)`: a SymPy rational or float truncates toward zero.
fn py_int(ctx: &Ctx<'_>, v: &Value) -> Result<bela_core::Integer> {
    use bela_core::Number;
    if let Value::Expr(e) = v {
        match e.as_number() {
            Some(Number::Rational(r)) => {
                return Ok(bela_core::Integer::from(
                    r.numer().to_big() / r.denom().to_big(),
                ));
            }
            Some(n @ Number::Float(_)) if n.to_f64().abs() < 9.0e15 => {
                return Ok(bela_core::Integer::from(n.to_f64().trunc() as i64));
            }
            _ => {}
        }
    }
    ctx.host.int(v)
}

/// `QQ.to_sympy(a)`: `Rational(int(a.numerator), int(a.denominator))`,
/// whatever `a` is.
fn qq_to_sympy(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    use bela_core::Number;
    let rational = |p: bela_core::Integer, q: bela_core::Integer| -> Result<Value> {
        let r = num_rational::BigRational::new(p.to_big(), q.to_big());
        Ok(Value::Expr(
            ctx.core.domain_to_sympy(&Coef::Rat(r), &Dom::QQ),
        ))
    };
    let one = || bela_core::Integer::from(1i64);
    match v {
        Value::Int(n) => rational(n.clone(), one()),
        Value::Bool(b) => rational(bela_core::Integer::from(i64::from(*b)), one()),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    e.dom == Dom::QQ
                } =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Value::Expr(ctx.core.domain_to_sympy(&e.coef, &Dom::QQ)))
        }
        Value::Expr(e)
            if matches!(
                e.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) =>
        {
            Ok(v.clone())
        }
        Value::Foreign(_) => {
            let p = ctx.host.get_method(v, "numerator")?;
            let q = ctx.host.get_method(v, "denominator")?;
            rational(ctx.host.int(&p)?, ctx.host.int(&q)?)
        }
        v => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'numerator'",
            ctx.host.type_name(v)
        )))),
    }
}

/// `K.map(seq)`: `K(item)` of each item of a nested list.
fn map(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    map_items(ctx, &k, &a.value(1))
}

fn items_of(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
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

fn map_items(ctx: &Ctx<'_>, k: &Dom, seq: &Value) -> Result<Value> {
    let mut out = vec![];
    for x in items_of(ctx, seq)? {
        if matches!(x, Value::List(_)) {
            out.push(map_items(ctx, k, &x)?);
        } else {
            out.push(Value::element(k, elements::new_element(ctx, k, &[x])?));
        }
    }
    Ok(Value::List(out))
}

/// `K.evalf(a, prec=None, **options)`: `K.to_sympy(a).evalf(prec, ...)`.
fn evalf(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let c = elements::elem(ctx, &a.value(1), &k)?;
    let e = ctx.core.domain_to_sympy(&c, &k);
    let prec = match a.value(2) {
        Value::None => Value::int(15),
        p => p,
    };
    let op = &crate::ops::basic::EVALF;
    let mut kw: Vec<(String, Value)> = a.varkw.clone();
    kw.retain(|(n, _)| op.index(n).is_some());
    let bound = bind(op, vec![Value::Expr(e), prec], kw)?;
    op.run(ctx, &bound)
}

/// `K.is_zero(a)`: `not a`.
fn is_zero(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    Ok(Value::Bool(elements::elem(ctx, &a.value(1), &k)?.is_zero()))
}

/// `K.is_one(a)`.
fn is_one(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    Ok(Value::Bool(k.is_one(&x)))
}

fn sign(
    ctx: &Ctx<'_>,
    a: &Args,
    test: fn(&Dom, &Coef) -> bool,
    of_number: fn(Ordering) -> bool,
) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    Ok(Value::Bool(
        k.sign_of_number(&x).map_or_else(|| test(&k, &x), of_number),
    ))
}

fn unary(ctx: &Ctx<'_>, a: &Args, f: impl Fn(&Dom, &Coef) -> Result<Coef>) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    Ok(out(&k, f(&k, &x)?))
}

fn binary(
    ctx: &Ctx<'_>,
    a: &Args,
    f: impl Fn(&Dom, &Coef, &Coef) -> Result<Coef>,
) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let y = elements::elem(ctx, &a.value(2), &k)?;
    Ok(out(&k, f(&k, &x, &y)?))
}

/// The error of `K.<op>(a, 0)` with the message of the element arithmetic
/// SymPy's domain runs (`int` for `ZZ`, `PythonMPQ` for `QQ`, ...).
fn zero_division(k: &Dom, x: &Coef, op: &str, e: PolyError) -> NativeError {
    if !matches!(e, PolyError::ZeroDivision) {
        return perr(e);
    }
    let shown = Value::element(k, x.clone()).py_str().unwrap_or_default();
    let int = |op: &str| {
        Error::ZeroDivision(
            if op == "rem" || op == "exquo" {
                "integer modulo by zero"
            } else {
                "integer division or modulo by zero"
            }
            .into(),
        )
    };
    NativeError::Core(match x {
        Coef::Int(_) => int(op),
        Coef::Rat(q) if q.numer().is_zero() => int("quo"),
        Coef::Rat(q) => Error::ZeroDivision(format!(
            "Zero divisor {}/0",
            if q.numer().is_negative() { "-1" } else { "1" }
        )),
        Coef::Poly(_) => Error::ZeroDivision("polynomial division".into()),
        Coef::GInt(_) => Error::ZeroDivision(format!("divmod({}, 0)", shown)),
        Coef::GRat(_) => Error::ZeroDivision(format!("{} / 0", shown)),
        _ => Error::ZeroDivision(String::new()),
    })
}

fn division(ctx: &Ctx<'_>, a: &Args, op: &str) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let y = elements::elem(ctx, &a.value(2), &k)?;
    let zd = |e| zero_division(&k, &x, op, e);
    Ok(match op {
        "quo" => out(&k, k.quo(&x, &y).map_err(zd)?),
        "rem" => out(&k, k.rem(&x, &y).map_err(zd)?),
        "div" => {
            let (q, r) = k.div(&x, &y).map_err(zd)?;
            Value::Tuple(vec![out(&k, q), out(&k, r)])
        }
        _ => match k.exquo(&x, &y) {
            Ok(q) => out(&k, q),
            Err(PolyError::ExactQuotientFailed) => {
                let show = |c: &Coef| elements::sstr(&k, c);
                return Err(NativeError::Core(Error::Polynomial(format!(
                    "ExactQuotientFailed: {} does not divide {} in {}",
                    show(&y)?,
                    show(&x)?,
                    k.name()
                ))));
            }
            Err(e) => return Err(zd(e)),
        },
    })
}

/// `K.cofactors(a, b)`.
fn cofactors(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let y = elements::elem(ctx, &a.value(2), &k)?;
    let g = k.try_gcd(&x, &y).map_err(perr)?;
    let cfa = k.quo(&x, &g).map_err(perr)?;
    let cfb = k.quo(&y, &g).map_err(perr)?;
    Ok(Value::Tuple(vec![out(&k, g), out(&k, cfa), out(&k, cfb)]))
}

/// `K.sum(args)`.
fn sum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let mut s = k.zero();
    for x in items_of(ctx, &a.value(1))? {
        s = k.add(&s, &elements::elem(ctx, &x, &k)?);
    }
    Ok(out(&k, s))
}

/// `K.characteristic()`.
fn characteristic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let c: BigInt = k.characteristic();
    Ok(Value::Int(bela_core::Integer::from(c)))
}

/// `K.real(a)` and `K.imag(a)`.
fn real_imag(ctx: &Ctx<'_>, a: &Args, real: bool) -> Result<Value> {
    let k = this(ctx, a)?;
    let v = a.value(1);
    // The base methods do not coerce their argument. ComplexField supplies
    // the coordinate-reading override; other domains use the base methods.
    if ctx.host.exports_containers() && !matches!(k, Dom::CC(_)) {
        return Ok(if real { v } else { out(&k, k.zero()) });
    }
    let x = elements::elem(ctx, &v, &k)?;
    Ok(match (&k, x) {
        (Dom::CC(p), Coef::Cplx(z, _)) => out(
            &Dom::RR(*p),
            Coef::Real(Box::new(if real { z.0 } else { z.1 }), *p),
        ),
        (_, x) if real => out(&k, x),
        _ => out(&k, k.zero()),
    })
}

fn is_positive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sign(c, a, Dom::is_positive, Ordering::is_gt)
}

fn is_negative(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sign(c, a, Dom::is_negative, Ordering::is_lt)
}

fn is_nonpositive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sign(c, a, Dom::is_nonpositive, Ordering::is_le)
}

fn is_nonnegative(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sign(c, a, Dom::is_nonnegative, Ordering::is_ge)
}

fn canonical_unit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(c, a, |d, x| Ok(d.canonical_unit(x)))
}

fn neg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(c, a, |d, x| Ok(d.neg(x)))
}

fn pos_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary(c, a, |_, x| Ok(x.clone()))
}

// A field's parts belong to its associated ring, not the field. Keep the
// existing coefficient computation and select its source result container.
fn fraction_part(c: &Ctx<'_>, a: &Args, numerator: bool) -> Result<Value> {
    let k = this(c, a)?;
    if matches!(k.agca(), Some(bela_polys::agca::AgcaRing::Frac(_))) {
        // The old field's source methods delegate to the actual DMF owner.
        // Returning a coefficient carrier in the field loses both its DMP
        // result class and caller overrides on numer/denom.
        return crate::object::attr::call(
            c,
            &a.value(1),
            if numerator { "numer" } else { "denom" },
            vec![],
        );
    }
    let x = elements::elem(c, &a.value(1), &k)?;
    let mut part = if numerator { k.numer(&x) } else { k.denom(&x) };
    let result_domain = match &k {
        Dom::QQ | Dom::QQ_I | Dom::Frac(_) => k.get_ring(),
        _ => k.clone(),
    };
    if matches!(k, Dom::QQ)
        && let Coef::Rat(integer) = part
    {
        part = Coef::Int(integer.numer().clone());
    }
    Ok(out(&result_domain, part))
}
fn numer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    fraction_part(c, a, true)
}

fn denom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    fraction_part(c, a, false)
}

/// `K.add(a, b)` and the like: SymPy's `a + b` ([`operators::binary`]),
/// whose result for two elements of `K`'s own type is `K`'s arithmetic.
fn operator(c: &Ctx<'_>, a: &Args, op: Arith) -> Result<Value> {
    let (x, y) = (a.value(1), a.value(2));
    if let Ok(k) = this(c, a)
        && elements::of_type(c, &k, &x)?
        && elements::of_type(c, &k, &y)?
    {
        let (x, y) = (elements::elem(c, &x, &k)?, elements::elem(c, &y, &k)?);
        return Ok(out(&k, operators::coef(op, &k, &x, &y)));
    }
    operators::binary(c, op, &x, &y)
}

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    operator(c, a, Arith::Add)
}

fn sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    operator(c, a, Arith::Sub)
}

fn mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    operator(c, a, Arith::Mul)
}

fn gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(c, a, |d, x, y| d.try_gcd(x, y).map_err(perr))
}

fn lcm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(c, a, |d, x, y| d.try_lcm(x, y).map_err(perr))
}

fn quo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(c, a, "quo")
}

fn rem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(c, a, "rem")
}

fn div(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(c, a, "div")
}

fn exquo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    division(c, a, "exquo")
}

fn real(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    real_imag(c, a, true)
}

fn imag(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    real_imag(c, a, false)
}

#[path = "aliases.rs"]
pub mod aliases;
#[path = "conversions.rs"]
pub mod conversions;
#[path = "element_methods.rs"]
pub mod element_methods;
#[path = "numeric.rs"]
pub mod numeric;
#[path = "subclasses.rs"]
pub mod subclasses;
#[path = "units.rs"]
pub mod units;

pub use aliases::*;
pub use units::*;

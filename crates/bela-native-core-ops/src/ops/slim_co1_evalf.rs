//! Numerical conversion kernels; adapters only marshal mpf/mpc data.
use num_bigint::BigInt;
use num_traits::{One, Zero};
use bela_core::{Context, Error, EvalfDictOptions, EvalfParts, EvalfQuad, Expr, Node, Number, Special};
use bela_mp::mpf::{self as mp, Mpf};

use crate::object::base;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
use super::slim_co1_numbers::{MpfTuple, mpf_tuple};
use super::tier1_evalf::{options, parts, strict};

fn error(e: bela_core::EvalfError) -> crate::NativeError {
    if let bela_core::EvalfError::PrecisionExhausted(message) = e {
        if let Some(e) = bela_core::take_pending_error() { return e.into(); }
        return crate::NativeError::Raised {
            module: "builtins", class: "ArithmeticError",
            args: vec![Value::str(&message)], message,
        };
    }
    super::tier1_evalf::error(e)
}

pub enum Mpmath {
    Integer(BigInt),
    Real(Mpf),
    Complex(Mpf, Mpf),
    /// Keep the node alive so adapters borrow its mpf without copying it.
    NativeFloat(Expr),
}

#[inline]
pub fn tuple_of(m: &Mpf) -> MpfTuple {
    (m.sign, m.man.clone(), m.exp.to_big(), m.bc)
}

pub fn quad_number(q: EvalfQuad) -> bela_core::Result<Mpmath> {
    let EvalfQuad::Parts(p) = q else {
        return Err(Error::NotImplemented("quad_to_mpmath of ComplexInfinity".into()));
    };
    Ok(match (p.re, p.im) {
        (re, Some(im)) => Mpmath::Complex(re.unwrap_or_else(Mpf::zero), im),
        (Some(re), None) => Mpmath::Real(re),
        (None, None) => Mpmath::Real(Mpf::zero()),
    })
}

#[inline]
pub fn special_mpmath(e: &Expr) -> Option<&'static str> {
    match e.node() {
        _ if e.is_zero() => Some("0"),
        Node::Number(Number::Float(f)) if f.is_zero() => Some("0"),
        Node::Special(Special::Infinity) => Some("inf"),
        Node::Special(Special::NegativeInfinity) => Some("-inf"),
        _ => None,
    }
}

fn fastlog(m: Option<&Mpf>) -> Option<BigInt> {
    match m {
        Some(m) if !m.man.is_zero() || m.bc != 0 => Some(m.exp.to_big() + m.bc),
        _ => None,
    }
}

fn size(q: &EvalfQuad) -> (Option<BigInt>, Option<BigInt>) {
    match q {
        EvalfQuad::Parts(p) => (fastlog(p.re.as_ref()), fastlog(p.im.as_ref())),
        EvalfQuad::Zoo => (None, None),
    }
}

pub fn bounded_precision(c: &Context, x: &Expr, eps: Option<&Expr>, m: Option<i64>) -> Result<i64> {
    let none = EvalfDictOptions::default();
    let mut m = BigInt::from(m.unwrap_or(0));
    if let Some(eps) = eps {
        let ok = matches!(eps.as_number(),
            Some(Number::Integer(_) | Number::Rational(_) | Number::Float(_)))
            && eps.as_number().is_some_and(Number::is_positive);
        if !ok {
            return Err(Error::InvalidArgument("eps must be positive".into()).into());
        }
        let inv = c.div(&c.one(), eps)?;
        let r = c.evalf_parts(&inv, 1, &none).map_err(error)?;
        m = size(&r).0.unwrap_or_else(|| BigInt::from(i64::MIN / 4));
    }
    let r = c.evalf_parts(x, 1, &none).map_err(error)?;
    let (nr, ni) = size(&r);
    let n = match (nr, ni) {
        (None, None) => None,
        (a, b) => Some::<BigInt>(a.unwrap_or_else(|| BigInt::from(i64::MIN / 4))
            .max(b.unwrap_or_else(|| BigInt::from(i64::MIN / 4))) + 1),
    };
    let p = match n {
        None => BigInt::from(1),
        Some(n) => (m + n + BigInt::from(1)).max(BigInt::from(1)),
    };
    i64::try_from(p).map_err(|_| Error::Overflow("too many digits in integer".into()).into())
}

#[inline]
pub fn to_mpmath(c: &Context, x: &Expr, prec: i64, allow_ints: bool) -> Result<Mpmath> {
    if allow_ints && let Some(Number::Integer(i)) = x.as_number() {
        return Ok(Mpmath::Integer(i.to_big()));
    }
    if let Some(m) = c.as_mpf_val(x, prec) {
        return Ok(Mpmath::Real(m));
    }
    match c.evalf_parts(x, prec, &EvalfDictOptions::default()) {
        Ok(q @ EvalfQuad::Parts(_)) => return Ok(quad_number(q)?),
        Ok(EvalfQuad::Zoo) => {},
        Err(bela_core::EvalfError::NotImplemented(_)) => {},
        Err(e) => return Err(error(e)),
    }
    let errmsg = || Error::InvalidArgument("cannot convert to mpmath number".into());
    let v = c.eval_evalf_at(x, prec).ok_or_else(errmsg)?;
    if matches!(v.as_number(), Some(Number::Float(_))) {
        return Ok(Mpmath::NativeFloat(v));
    }
    let (re, im) = c.as_real_imag_pub(&v)?;
    let part = |p: &Expr| -> bela_core::Result<Mpf> {
        match p.as_number() {
            Some(Number::Integer(i)) if allow_ints => Ok(mp::from_int(i.to_big(), 0, mp::Rnd::Nearest)),
            Some(Number::Float(f)) => Ok(f.mpf().clone()),
            _ => Err(errmsg()),
        }
    };
    Ok(Mpmath::Complex(part(&re)?, part(&im)?))
}

pub fn rational_mpmath(x: &Expr, prec: i64, rnd: &str) -> bela_core::Result<Mpf> {
    let (p, q) = match x.as_number() {
        Some(Number::Integer(i)) => (i.to_big(), BigInt::one()),
        Some(Number::Rational(r)) => (r.numer().to_big(), r.denom().to_big()),
        _ => return Err(Error::Type("expected a Rational".into())),
    };
    let rnd = match rnd {
        "f" => mp::Rnd::Floor, "c" => mp::Rnd::Ceiling,
        "d" => mp::Rnd::Down, "u" => mp::Rnd::Up,
        _ => mp::Rnd::Nearest,
    };
    mp::from_rational(&p, &q, prec, rnd).map_err(|_| Error::InvalidArgument("zero denominator".into()))
}

pub fn add_mpc(c: &Context, x: &Expr) -> bela_core::Result<(MpfTuple, MpfTuple)> {
    let (h, t) = c.as_real_imag_parts_of_pure(x).ok_or_else(|| Error::Attribute(
        "Cannot convert Add to mpc. Must be of the form Number + Number*I".into(),
    ))?;
    let mpf = |n: &Number| match n {
        Number::Float(f) => f.mpf().clone(), n => n.to_mpf(53),
    };
    Ok((tuple_of(&mpf(&h)), tuple_of(&mpf(&t))))
}

pub fn mul_mpc(c: &Context, x: &Expr) -> bela_core::Result<(MpfTuple, MpfTuple)> {
    let fail = || Error::Attribute("Cannot convert Mul to mpc. Must be of the form Number*I".into());
    if !x.is_constant() { return Err(fail()); }
    let (_, im) = c.as_real_imag_parts_of_pure(x).ok_or_else(fail)?;
    let mpf = match im { Number::Float(f) => f.mpf().clone(), n => n.to_mpf(53) };
    Ok((tuple_of(&Mpf::zero()), tuple_of(&mpf)))
}

fn raw(m: &Mpf) -> Value {
    Value::Tuple(vec![Value::int(m.sign.into()),
        Value::Int(m.man.clone().into()), Value::Int(m.exp.to_big().into()), Value::int(m.bc)])
}

fn export(c: &Ctx<'_>, number: Mpmath) -> Result<Value> {
    let (method, argument, re, im) = match number {
        Mpmath::Integer(i) => return Ok(Value::Int(i.into())),
        Mpmath::Real(re) => ("make_mpf", raw(&re), re, None),
        Mpmath::NativeFloat(e) => {
            let Some(Number::Float(f)) = e.as_number() else { unreachable!() };
            let re = f.mpf().clone();
            ("make_mpf", raw(&re), re, None)
        }
        Mpmath::Complex(re, im) => ("make_mpc", Value::Tuple(vec![raw(&re), raw(&im)]), re, Some(im)),
    };
    base::call_global(c, "mpmath", method, vec![argument], vec![],
        |c, _| super::tier1_poly_finish::mp_value(c, re, im))
}

pub static TO_MPMATH: Op = Op::function(
    "Expr._to_mpmath", "sympy.core.evalf.EvalfMixin._to_mpmath",
    &[pos("e", Ty::Any), pos("prec", Ty::Int), opt("allow_ints", Ty::Truthy, Lit::Bool(true))], Ty::Any,
    |c, a| export(c, to_mpmath(c.core, &c.convert(&a.value(0))?, a.int(c, 1)?, a.truthy(c, 2)?)?),
);
pub static RATIONAL_MPMATH: Op = Op::function(
    "Rational._mpmath_", "sympy.core.numbers.Rational._mpmath_",
    &[pos("r", Ty::Any), pos("prec", Ty::Int), pos("rnd", Ty::Str)], Ty::Any,
    |c, a| export(c, Mpmath::Real(rational_mpmath(&c.convert(&a.value(0))?,
        a.int(c, 1)?, &c.string(&a.value(2), "rnd")?)?)),
);
pub static ADD_MPC: Op = Op::function(
    "Add._mpc_", "sympy.core.add.Add._mpc_", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| { let (re, im) = add_mpc(c.core, &c.convert(&a.value(0))?)?;
        let m = |(sign, man, exp, bc): MpfTuple| raw(&Mpf::new(sign, man, exp, bc));
        Ok(Value::Tuple(vec![m(re), m(im)])) },
);
pub static MUL_MPC: Op = Op::function(
    "Mul._mpc_", "sympy.core.mul.Mul._mpc_", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| { let (re, im) = mul_mpc(c.core, &c.convert(&a.value(0))?)?;
        let m = |(sign, man, exp, bc): MpfTuple| raw(&Mpf::new(sign, man, exp, bc));
        Ok(Value::Tuple(vec![m(re), m(im)])) },
);
pub static BOUNDED_ERROR: Op = Op::function(
    "_evalf_with_bounded_error", "sympy.core.evalf._evalf_with_bounded_error",
    &[pos("x", Ty::Any), opt("eps", Ty::Any, Lit::None), opt("m", Ty::Any, Lit::None),
        opt("options", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let m_value = a.value(2);
        let m = if m_value.is_none() || c.host.same_object(&m_value, &Value::None) { None } else { Some(a.int(c, 2)?) };
        let x = strict(c, &a.value(0))?;
        let eps_value = a.value(1);
        let eps = if eps_value.is_none() || c.host.same_object(&eps_value, &Value::None) { None } else { Some(strict(c, &eps_value)?) };
        let p = bounded_precision(c.core, &x, eps.as_ref(), m)?;
        let o = options(c, &a.value(3))?;
        Ok(match c.core.evalf_parts(&x, p, &o).map_err(error)? {
            EvalfQuad::Zoo => Value::Expr(c.core.special(Special::ComplexInfinity)),
            EvalfQuad::Parts(p) => parts(&p),
        })
    },
).borrow_objects();
pub static AS_MPMATH: Op = Op::function(
    "as_mpmath", "sympy_bela._runtime.as_mpmath",
    &[pos("x", Ty::Any), pos("prec", Ty::Int), pos("options", Ty::Any)], Ty::Any,
    |c, a| {
        let e = c.sympify_expr(&a.value(0))?;
        if let Some(text) = special_mpmath(&e) {
            return base::call_global(c, "mpmath", "mpf", vec![Value::str(text)], vec![], |c, _| {
                let m = match text { "inf" => Mpf::inf(), "-inf" => Mpf::ninf(), _ => Mpf::zero() };
                super::tier1_poly_finish::mp_value(c, m, None)
            });
        }
        let o = options(c, &a.value(2))?;
        export(c, quad_number(c.core.evalf_parts(&e, a.int(c, 1)?, &o).map_err(error)?)?)
    },
).borrow_objects();
pub static QUAD_TO_MPMATH: Op = Op::function(
    "quad_to_mpmath", "sympy.core.evalf.quad_to_mpmath",
    &[pos("q", Ty::Any), opt("ctx", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let q = a.value(0);
        if c.host.basic_expr(&q)?.is_some_and(|e| matches!(e.node(), Node::Special(Special::ComplexInfinity))) {
            return export(c, quad_number(EvalfQuad::Zoo)?);
        }
        let class = c.host.module_value("builtins", "tuple", Value::Class("tuple".into()))?;
        if !c.host.instance_of(&q, &class)? {
            return Err(Error::Type(format!("'{}' object cannot be converted to 'PyTuple'", c.host.type_name(&q))).into());
        }
        let re = c.host.item_object(c, &q, &Value::int(0))?;
        let im = c.host.item_object(c, &q, &Value::int(1))?;
        let mpf = |v: &Value| -> Result<Option<Mpf>> {
            if !c.truthy(v)? { return Ok(None); }
            let (s, m, e, b) = mpf_tuple(c, v)?;
            Ok(Some(Mpf::new(s, m, e, b)))
        };
        export(c, quad_number(EvalfQuad::Parts(EvalfParts {
            re: mpf(&re)?, im: mpf(&im)?, re_acc: None, im_acc: None,
        }))?)
    },
).borrow_objects();

crate::register_ops! { TO_MPMATH, RATIONAL_MPMATH, ADD_MPC, MUL_MPC, BOUNDED_ERROR, AS_MPMATH, QUAD_TO_MPMATH }

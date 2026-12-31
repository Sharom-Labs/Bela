//! Numeric construction and scalar codecs, with typed hot-path entry points.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Context, Error, Expr, Integer, Number, Special};
use bela_core::number::decimal::{decimal_fraction, exact_decimal_ratio, reduced};
use bela_mp::{Mpf, MpError};

pub type MpfTuple = (u8, BigInt, BigInt, i64);

#[inline]
pub fn truncate(p: BigInt, q: &BigInt) -> BigInt {
    if p.is_negative() { -((-p).div_floor(q)) } else { p.div_floor(q) }
}

pub fn zero_denominator(c: &Context, zero: bool) -> bela_core::Result<Expr> {
    if zero && bela_core::divide_raises() {
        return Err(Error::InvalidArgument("Indeterminate 0/0".into()));
    }
    Ok(c.special(if zero { Special::NaN } else { Special::ComplexInfinity }))
}

#[inline]
pub fn rational(c: &Context, p: Integer, q: Integer) -> bela_core::Result<Expr> {
    if q.is_zero() {
        zero_denominator(c, p.is_zero())
    } else {
        c.rational(p, q)
    }
}

#[inline]
pub fn rational_fraction(
    c: &Context,
    (pn, pd): (BigInt, BigInt),
    (qn, qd): (BigInt, BigInt),
) -> bela_core::Result<Expr> {
    if qn.is_zero() {
        return zero_denominator(c, pn.is_zero());
    }
    let (p, q) = (pn * qd, pd * qn);
    if q.is_zero() {
        return Ok(c.special(if p.is_zero() { Special::NaN } else { Special::ComplexInfinity }));
    }
    c.rational(p, q)
}

#[inline]
pub fn cross_fraction((pn, pd): (BigInt, BigInt), (qn, qd): (BigInt, BigInt)) -> (BigInt, BigInt) {
    (pn * qd, pd * qn)
}

#[inline]
pub fn rational_gcd_with<E>(c: &Context, p: BigInt, q: BigInt,
    gcd: impl FnOnce() -> std::result::Result<BigInt, E>,
    error: impl FnOnce(Error) -> E) -> std::result::Result<Expr, E> {
    if q.is_zero() { return zero_denominator(c, p.is_zero()).map_err(error); }
    Ok(rational_gcd(c, p, q, gcd()?))
}

#[inline]
pub fn rational_gcd(c: &Context, mut p: BigInt, mut q: BigInt, g: BigInt) -> Expr {
    if q.is_negative() {
        q = -q;
        p = -p;
    }
    if g > BigInt::one() {
        p = p.div_floor(&g);
        q = q.div_floor(&g);
    }
    c.number(Number::rational_unreduced(Integer::from_big(p), Integer::from_big(q)))
}

/// `int(m)`: truncated towards zero.
pub fn mpf_truncated(m: &MpfTuple) -> std::result::Result<BigInt, MpError> {
    bela_mp::mpf::to_int(&Mpf::new(m.0, m.1.clone(), m.2.clone(), m.3), None)
}

#[inline]
pub fn mpf_ratio(m: &MpfTuple) -> std::result::Result<(BigInt, BigInt), MpError> {
    let v = Mpf::new(m.0, m.1.clone(), m.2.clone(), m.3);
    let (p, q) = bela_mp::mpf::to_rational(&v)?;
    let g = p.gcd(&q);
    if g.is_zero() { Ok((p, q)) } else { Ok((p / &g, q / g)) }
}

#[inline]
pub fn float_new_mpf(
    c: &Context,
    mpf: MpfTuple,
    prec: i64,
    zero: bool,
) -> bela_core::Result<Expr> {
    if mpf.1.is_zero() {
        match (mpf.0, mpf.2.to_i64(), mpf.3) {
            (0, Some(0), 0) if zero => return Ok(c.zero()),
            (0, Some(-123), -1) => return Ok(c.special(Special::NaN)),
            (0, Some(-456), -2) => return Ok(c.special(Special::Infinity)),
            (1, Some(-789), -3) => return Ok(c.special(Special::NegativeInfinity)),
            _ => {}
        }
    }
    let (sign, man, exp, bc) = mpf;
    let m = c.normalize_mpf(Mpf::new(sign, man, exp, bc), prec);
    let f = bela_core::Float::from_mpf(m, prec)
        .ok_or_else(|| Error::Type("not a finite mpf".into()))?;
    Ok(c.number(Number::Float(f)))
}

#[inline]
pub fn float_tuple_special(man: &BigInt, bc: i64) -> Option<Special> {
    if man.is_zero() && bc != 0 {
        Some(match bc {
            -1 => Special::NaN, -2 => Special::Infinity, _ => Special::NegativeInfinity,
        })
    } else { None }
}

#[inline]
pub fn float_tuple(c: &Context, mpf: MpfTuple, prec: i64, zero: bool) -> Expr {
    let (sign, man, exp, bc) = mpf;
    if let Some(s) = float_tuple_special(&man, bc) { return c.special(s); }
    c.float_mpf(Mpf::new(sign, man, exp, bc), prec, zero)
}

#[inline]
pub fn float_int_valued(value: f64) -> bool {
    value.fract() == 0.0
}

#[inline]
pub fn mpf_int_valued(m: &MpfTuple) -> bool {
    m.2 >= BigInt::zero()
}

pub fn number_int_valued(value: &Number) -> bool {
    match value {
        Number::Integer(_) => true,
        Number::Float(f) => f.mpf().exp.to_big() >= BigInt::zero(),
        _ => false,
    }
}

pub fn mp_error(error: MpError) -> Error {
    match error {
        MpError::Memory => Error::Memory,
        MpError::UnboundLocal(m) => Error::UnboundLocal(m.into()),
        MpError::Overflow => Error::Overflow("too many digits in integer".into()),
        MpError::ShiftOverflow => Error::ShiftOverflow,
        MpError::OverflowMessage(m) => Error::Overflow(m.into()),
        MpError::ZeroDivision => Error::ZeroDivision("division by zero".into()),
        MpError::ZeroDivisionMessage(m) => Error::ZeroDivision(m.into()),
        MpError::ComplexResult => Error::NotImplemented("identify: complex intermediate".into()),
        MpError::Value(m) => Error::InvalidArgument(m.into()),
        MpError::Type(m) => Error::Type(m.into()),
        MpError::NoConvergence(m) => Error::NoConvergence(m.into()),
    }
}

pub fn integer(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(e) = c.host.basic_expr(value)?
        && let Some((p, q)) = super::slim_co1_intfunc::fraction(&e)
    {
        return Ok(c.core.integer(Integer::from_big(truncate(p, &q))));
    }
    let value = match value {
        Value::Str(s) => Value::str(&s.replace(' ', "")),
        _ => match c.host.str_arg(value) {
            Some(s) => Value::str(&s.replace(' ', "")),
            None => value.clone(),
        },
    };
    Ok(c.core.integer(c.host.int(&value)?))
}

pub fn fraction_literal(s: &str) -> bela_core::Result<Option<(BigInt, BigInt)>> {
    if s.matches('/').count() > 1 {
        return Ok(None);
    }
    let s = s.replace(' ', "");
    let fast = match s.rsplit_once('/') {
        Some((p, q)) => decimal_fraction(p).zip(decimal_fraction(q))
            .filter(|(_, (qn, _))| !qn.is_zero())
            .map(|((pn, pd), (qn, qd))| reduced(pn * qd, pd * qn)),
        None => decimal_fraction(&s),
    };
    if fast.is_some() { Ok(fast) } else { exact_decimal_ratio(&s) }
}

pub fn fraction_fallback(
    c: &Ctx<'_>, value: &Value, builtin_numeric: Option<bool>,
) -> Result<(BigInt, BigInt)> {
    let class = c.host.module_value("fractions", "Fraction", Value::Class("fractions.Fraction".into()))?;
    let text = c.host.str_arg(value);
    let result = if let Some(text) = text {
        let invalid = || Error::Type(format!("invalid input: {text}"));
        if text.matches('/').count() > 1 {
            return Err(invalid().into());
        }
        let text = text.replace(' ', "");
        if !c.host.exports_containers() {
            if let Some((p, q)) = text.rsplit_once('/') {
                let decimal = bela_core::number::decimal::decimal_fraction;
                if let (Some((pn, pd)), Some((qn, qd))) = (decimal(p), decimal(q)) {
                    if qn.is_zero() {
                        return Err(Error::ZeroDivision("Fraction(1, 0)".into()).into());
                    }
                    return Ok(bela_core::number::decimal::reduced(pn * qd, pd * qn));
                }
            }
            return Err(invalid().into());
        }
        match text.rsplit_once('/') {
            Some((p, q)) => {
                let p = c.host.call(&class, vec![Value::str(p)])?;
                let q = c.host.call(&class, vec![Value::str(q)])?;
                c.host.div(c.core, &p, &q)?
            }
            None => match c.host.call(&class, vec![Value::str(&text)]) {
                Ok(result) => result,
                Err(e) if c.host.is_value_error(&e) => return Err(invalid().into()),
                Err(e) => return Err(e),
            },
        }
    } else {
        let numeric = match builtin_numeric {
            Some(numeric) => numeric,
            None => {
                let int = c.host.module_value("builtins", "int", Value::Class("int".into()))?;
                let float = c.host.module_value("builtins", "float", Value::Class("float".into()))?;
                c.host.instance_of(value, &int)? || c.host.instance_of(value, &float)?
            }
        };
        if numeric || c.host.instance_of(value, &class)? {
            c.host.call(&class, vec![value.clone()])?
        } else {
            if let Ok(e) = c.sympify_expr(value)
                && let Some(Number::Integer(_) | Number::Rational(_)) = e.as_number()
                && let Some(r) = e.as_number().and_then(Number::to_big_rational)
            {
                return Ok((r.numer().clone(), r.denom().clone()));
            }
            return Err(Error::Type(format!("invalid input: {}", c.host.repr(value)?)).into());
        }
    };
    Ok((c.host.index_integer(&c.host.get_attr(&result, "numerator")?)?.to_big(),
        c.host.index_integer(&c.host.get_attr(&result, "denominator")?)?.to_big()))
}

fn fraction(c: &Ctx<'_>, value: &Value) -> Result<(BigInt, BigInt)> {
    if matches!(value, Value::Foreign(_))
        && let Some(v) = c.host.primitive_scalar(value)?
    {
        return fraction(c, &v);
    }
    if let Some(e) = c.host.basic_expr(value)? {
        if let Some(pair) = super::slim_co1_intfunc::fraction(&e) {
            return Ok(pair);
        }
        if let Some(Number::Float(f)) = e.as_number() {
            let m = f.mpf();
            return mpf_ratio(&(m.sign, m.man.clone(), m.exp.to_big(), m.bc))
                .map_err(|e| mp_error(e).into());
        }
    }
    match value {
        Value::Int(n) => Ok((n.to_big(), BigInt::one())),
        Value::Bool(b) => Ok((BigInt::from(u8::from(*b)), BigInt::one())),
        Value::Float(x) => bela_core::number::decimal::float_fraction(*x)
            .ok_or_else(|| if x.is_nan() {
                Error::InvalidArgument("cannot convert NaN to integer ratio".into()).into()
            } else {
                Error::Overflow("cannot convert Infinity to integer ratio".into()).into()
            }),
        Value::Str(s) => match fraction_literal(s)? {
            Some(pair) => Ok(pair),
            None => fraction_fallback(c, value, None),
        },
        _ => fraction_fallback(c, value, None),
    }
}

pub static INTEGER: Op = Op::function(
    "Integer.__new__", "sympy.core.numbers.Integer.__new__",
    &[pos("cls", Ty::Any), pos("i", Ty::Any)], Ty::Any,
    |c, a| Ok(Value::Expr(integer(c, &a.value(1))?)),
);
pub static RATIONAL: Op = Op::function(
    "Rational.__new__", "sympy.core.numbers.Rational.__new__",
    &[pos("cls", Ty::Any), pos("p", Ty::Any), opt("q", Ty::Any, Lit::None),
        opt("gcd", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let input = a.value(1);
        let denominator = a.value(2);
        let gcd = a.value(3);
        let skip_gcd = if denominator.is_none() && !gcd.is_none() {
            let expression = c.host.basic_expr(&input)?;
            let float = c.host.module_value("builtins", "float", Value::Class("float".into()))?;
            matches!(expression.as_ref().and_then(Expr::as_number),
                Some(Number::Integer(_) | Number::Rational(_) | Number::Float(_)))
                || matches!(input, Value::Float(_)) || c.host.instance_of(&input, &float)?
                || c.host.str_arg(&input).is_some()
        } else { false };
        let p = fraction(c, &input)?;
        let q = if denominator.is_none() { (BigInt::one(), BigInt::one()) }
            else { fraction(c, &denominator)? };
        if gcd.is_none() || skip_gcd {
            return Ok(Value::Expr(rational_fraction(c.core, p, q)?));
        }
        let (p, q) = cross_fraction(p, q);
        c.host.deprecation_warning("gcd is deprecated in Rational, use nsimplify instead",
            "1.11", "deprecated-rational-gcd", 2)?;
        Ok(Value::Expr(rational_gcd_with(c.core, p, q,
            || Ok(c.host.index_integer(&gcd)?.to_big()), crate::NativeError::from)?))
    },
).borrow_objects();
pub static INT_VALUED: Op = Op::function(
    "int_valued", "sympy.core.numbers.int_valued",
    &[pos("x", Ty::Any)], Ty::Any,
    |c, a| {
        let value = a.value(0);
        let int = c.host.module_value("builtins", "int", Value::Class("int".into()))?;
        let result = if matches!(value, Value::Int(_) | Value::Bool(_))
            || c.host.instance_of(&value, &int)?
        {
            true
        } else if let Some(e) = c.host.basic_expr(&value)? {
            e.as_number().is_some_and(number_int_valued)
        } else if let Value::Float(f) = value {
            float_int_valued(f)
        } else {
            let float = c.host.module_value("builtins", "float", Value::Class("float".into()))?;
            let class = crate::object::base::type_of(c, &value)?;
            c.host.same_object(&class, &float) && float_int_valued(c.host.float(&value)?)
        };
        Ok(Value::Bool(result))
    },
).borrow_objects();

pub fn mpf_tuple(c: &Ctx<'_>, value: &Value) -> Result<MpfTuple> {
    let xs = match value {
        Value::Tuple(xs) => xs.clone(),
        _ => c.host.iter_items(value, true)?.ok_or_else(|| Error::Type(
            format!("'{}' object cannot be converted to 'PyTuple'", c.host.type_name(value)),
        ))?,
    };
    if xs.len() != 4 {
        return Err(Error::InvalidArgument(format!("expected tuple of length 4, but got tuple of length {}", xs.len())).into());
    }
    let sign = c.host.index_integer(&xs[0])?;
    let sign = sign.to_big().to_u8().ok_or_else(|| Error::Overflow(
        if sign.is_negative() { "can't convert negative int to unsigned" }
        else { "out of range integral type conversion attempted" }.into(),
    ))?;
    Ok((sign, c.host.index_integer(&xs[1])?.to_big(),
        c.host.index_integer(&xs[2])?.to_big(), c.index(&xs[3], "bc")?))
}

pub static FLOAT_NEW_MPF: Op = Op::function(
    "Float._new", "sympy.core.numbers.Float._new",
    &[pos("cls", Ty::Any), pos("mpf", Ty::Any), pos("prec", Ty::Int),
        opt("zero", Ty::Truthy, Lit::Bool(true))], Ty::Any,
    |c, a| Ok(Value::Expr(float_new_mpf(c.core, mpf_tuple(c, &a.value(1))?,
        a.int(c, 2)?, a.truthy(c, 3)?)?)),
);

pub static MPF_RATIO: Op = Op::function(
    "_co1_mpf_ratio", "sympy_bela._runtime._co1_mpf_ratio",
    &[pos("mpf", Ty::Any)], Ty::Any,
    |c, a| {
        let (p, q) = mpf_ratio(&mpf_tuple(c, &a.value(0))?).map_err(mp_error)?;
        Ok(Value::Tuple(vec![Value::Int(Integer::from_big(p)), Value::Int(Integer::from_big(q))]))
    },
);

pub static FLOAT_TUPLE: Op = Op::function(
    "_float_tuple", "sympy_bela._runtime._float_tuple",
    &[pos("mpf", Ty::Any), pos("precision", Ty::Int), pos("zero", Ty::Truthy)], Ty::Any,
    |c, a| {
        let precision = a.int(c, 1)?;
        let zero = a.truthy(c, 2)?;
        let value = a.value(0);
        let xs = match &value {
            Value::Tuple(xs) => xs.clone(),
            _ => c.host.iter_items(&value, true)?.ok_or_else(|| Error::Type(
                format!("'{}' object cannot be converted to 'PyTuple'", c.host.type_name(&value)),
            ))?,
        };
        if xs.len() != 4 {
            return Err(Error::InvalidArgument(format!("expected tuple of length 4, but got tuple of length {}", xs.len())).into());
        }
        let man = c.host.int(&xs[1])?.to_big();
        let bc = c.index(&Value::Int(c.host.int(&xs[3])?), "bc")?;
        if let Some(s) = float_tuple_special(&man, bc) { return Ok(Value::Expr(c.core.special(s))); }
        let sign = c.host.int(&xs[0])?;
        let sign = sign.to_big().to_u8().ok_or_else(|| Error::Overflow(
            if sign.is_negative() { "can't convert negative int to unsigned" }
            else { "out of range integral type conversion attempted" }.into(),
        ))?;
        let exp = c.host.int(&xs[2])?.to_big();
        Ok(Value::Expr(float_tuple(c.core, (sign, man, exp, bc), precision, zero)))
    },
);

crate::register_ops! { INTEGER, RATIONAL, INT_VALUED, FLOAT_NEW_MPF, MPF_RATIO, FLOAT_TUPLE }

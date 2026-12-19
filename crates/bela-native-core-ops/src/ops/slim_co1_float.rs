//! Float literal validation and decoded Decimal arithmetic.
use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Expr, Node, Number, Special};
use bela_mp::{Rnd, mpf};
use crate::op::{Lit, Ty, opt, pos};
use crate::object::attr;
use crate::{Ctx, Op, Result, Value};
use super::slim_co1_numbers as numbers;

pub enum Literal {
    Text(String),
    Special(Special),
}

#[inline]
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

#[inline]
pub fn literal_float(s: &str) -> bool {
    let (mantissa, exponent) = match s.split('e').collect::<Vec<_>>()[..] {
        [m] => (m, "1"),
        [m, e] => {
            let e = e.strip_prefix(['+', '-']).unwrap_or(e);
            if e.is_empty() { return false; }
            (m, e)
        }
        _ => return false,
    };
    let (int, frac) = match mantissa.split('.').collect::<Vec<_>>()[..] {
        [i] => (i, "1"),
        [i, f] => (i, f),
        _ => return false,
    };
    if int.is_empty() && frac.is_empty() { return false; }
    let int = int.strip_prefix(['+', '-']).unwrap_or(int);
    let int = if int.is_empty() { "1" } else { int };
    let frac = if frac.is_empty() { "1" } else { frac };
    [int, frac, exponent].iter().all(|part| {
        part.split('_').all(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit()))
    })
}

#[inline]
pub fn normalize_literal(s: &str) -> bela_core::Result<Literal> {
    let given = s.trim_matches(is_py_space).to_string();
    let mut t = given.replace(' ', "_").to_lowercase();
    if t.starts_with('.') && t.chars().count() > 1 {
        t = format!("0{t}");
    } else if t.starts_with("-.") && t.chars().count() > 2 {
        t = format!("-0.{}", &t[2..]);
    } else if t == "inf" || t == "+inf" {
        return Ok(Literal::Special(Special::Infinity));
    } else if t == "-inf" {
        return Ok(Literal::Special(Special::NegativeInfinity));
    } else if t == "nan" {
        return Ok(Literal::Special(Special::NaN));
    } else if !literal_float(&t) {
        return Err(Error::InvalidArgument(format!("string-float not recognized: {given}")));
    }
    Ok(Literal::Text(t))
}

pub static FLOAT_LITERAL: Op = Op::function(
    "_co1_float_literal", "sympy_bela._runtime._co1_float_literal", &[pos("s", Ty::Str)], Ty::Any,
    |c, a| Ok(match normalize_literal(&c.string(&a.value(0), "s")?)? {
        Literal::Text(s) => Value::str(&s),
        Literal::Special(s) => Value::Expr(c.core.special(s)),
    }),
);

#[derive(Clone, Copy, PartialEq)]
pub enum Prec { None, Null, Value(i64) }

#[inline]
pub fn validate_precision(dps: Prec, precision: Prec) -> bela_core::Result<()> {
    if dps != Prec::None && precision != Prec::None {
        Err(Error::InvalidArgument("Both decimal and binary precision supplied. Supply only one. ".into()))
    } else { Ok(()) }
}

#[derive(Clone, Copy)]
pub enum StringPrecision { Fixed(i64), Default, Automatic }

#[inline]
pub fn default_precision() -> i64 { bela_core::dps_to_prec(15) }
#[inline]
pub fn integer_default_precision(n: &BigInt) -> i64 {
    let digits = i64::try_from(n.abs().to_string().len()).expect("decimal digits fit i64");
    bela_core::dps_to_prec(digits.max(15))
}
#[inline]
pub fn numpy_precision(mantissa: i64) -> i64 { mantissa + 1 }

#[inline]
pub fn string_precision(dps: Prec, precision: Prec) -> StringPrecision {
    match (dps, precision) {
        (Prec::None, Prec::None) => StringPrecision::Default,
        (Prec::Null, Prec::None) | (Prec::None, Prec::Null) => StringPrecision::Automatic,
        (_, Prec::Value(p)) => StringPrecision::Fixed(p),
        (Prec::Value(d), _) => StringPrecision::Fixed(bela_core::dps_to_prec(d)),
        _ => unreachable!("precision is validated"),
    }
}

pub fn decimal_unrecognized(s: &str) -> Error {
    Error::InvalidArgument(format!("string-float not recognized by Decimal: {s}"))
}

pub fn cannot_mpf(repr: impl std::fmt::Display) -> Error { Error::Type(format!("cannot create mpf from {repr}")) }
pub fn decimal_unexpected(value: impl std::fmt::Display) -> Error {
    Error::InvalidArgument(format!("unexpected decimal value {value}"))
}
pub fn malformed_mpf(value: impl std::fmt::Display) -> Error {
    Error::InvalidArgument(format!("malformed mpf: {value}"))
}

#[inline]
pub fn mpf_sign(sign: &BigInt) -> bool { sign.is_zero() || sign.is_one() }
#[inline]
pub fn mpf_mantissa(man: &BigInt) -> bool { !man.is_negative() }
#[inline]
pub fn mantissa_bits(man: &BigInt) -> i64 { i64::try_from(man.bits()).expect("mantissa bit count fits i64") }
#[inline]
pub fn hex_mantissa(h: &str) -> bela_core::Result<BigInt> {
    let h = h.strip_prefix("0x").unwrap_or(h);
    let h = h.strip_suffix('L').unwrap_or(h);
    if h.is_empty() { Ok(BigInt::zero()) } else {
        BigInt::parse_bytes(h.as_bytes(), 16).ok_or_else(||
            Error::InvalidArgument(format!("invalid literal for int() with base 16: {h:?}")))
    }
}

#[derive(Clone, Copy)]
pub enum FloatClass { Zero, Special(Special), Finite }
#[inline]
pub fn classify_float(value: f64) -> FloatClass {
    if value == 0.0 { FloatClass::Zero }
    else if value == f64::INFINITY { FloatClass::Special(Special::Infinity) }
    else if value == f64::NEG_INFINITY { FloatClass::Special(Special::NegativeInfinity) }
    else if value.is_nan() { FloatClass::Special(Special::NaN) }
    else { FloatClass::Finite }
}

pub enum Input<'a> {
    Text(&'a str),
    Float(f64),
    Object { value: &'a Value, float: Option<f64>, integer: bool },
}

pub enum Argument { Float(f64), Text(String), Other(Value) }

pub fn null_precision_error() -> Error {
    Error::InvalidArgument("The null string can only be used when the number to Float is passed as a string or an integer.".into())
}

pub fn from_str(c: &bela_core::Context, s: &str, prec: i64) -> bela_core::Result<Expr> {
    let m = mpf::from_str(s, prec, Rnd::Nearest)
        .map_err(|e| match e {
            bela_mp::mpf::MpError::Overflow => Error::Overflow("decimal Float precision is too large".into()),
            _ => Error::InvalidArgument(format!("string-float not recognized: {s}")),
        })?;
    Ok(c.float_mpf(m, prec, false))
}

pub fn from_float(c: &bela_core::Context, x: f64, prec: i64) -> Expr {
    c.float_mpf(mpf::from_float(x, prec, Rnd::Nearest), prec, false)
}

fn instance(c: &Ctx<'_>, value: &Value, module: &str, name: &str, fallback: &str) -> Result<bool> {
    let class = c.host.module_value(module, name, Value::Class(fallback.into()))?;
    c.host.instance_of(value, &class)
}

fn is_basic(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if matches!(value, Value::Expr(_)) { return Ok(true); }
    c.host.instance_of(value, &Value::Class("Basic".into()))
}

fn is_float(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    Ok(c.host.basic_expr(value)?.is_some_and(|e| matches!(e.as_number(), Some(Number::Float(_)))))
}

fn integer(c: &Ctx<'_>, value: &Value) -> Result<Option<BigInt>> {
    Ok(c.host.basic_expr(value)?.and_then(|e| match e.as_number() {
        Some(Number::Integer(i)) => Some(i.to_big()), _ => None,
    }))
}

fn is_numpy(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() { return Ok(false); }
    let class = c.host.class_of(value)?;
    let module = c.host.get_attr(&class, "__module__")?;
    Ok(c.string_value(&module).is_some_and(|s| s == "numpy"))
}

fn sequence(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    match value {
        Value::Tuple(xs) | Value::List(xs) => Ok(Some(xs.clone())),
        _ => c.host.iter_items(value, true),
    }
}

fn tuple(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    if matches!(value, Value::Tuple(_)) || instance(c, value, "builtins", "tuple", "tuple")? {
        return sequence(c, value);
    }
    Ok(None)
}

fn int(c: &Ctx<'_>, value: &Value) -> Result<BigInt> { Ok(c.host.int(value)?.to_big()) }

pub fn tuple_value(c: &Ctx<'_>, value: &Value, prec: i64, zero: bool) -> Result<Value> {
    let xs = tuple(c, value)?.ok_or_else(|| Error::Type(format!(
        "'{}' object cannot be converted to 'PyTuple'", c.host.type_name(value))))?;
    if xs.len() != 4 {
        return Err(Error::InvalidArgument(format!("expected tuple of length 4, but got tuple of length {}", xs.len())).into());
    }
    let man = int(c, &xs[1])?;
    let bc = c.index(&Value::Int(c.host.int(&xs[3])?), "bc")?;
    if let Some(s) = numbers::float_tuple_special(&man, bc) { return Ok(Value::Expr(c.core.special(s))); }
    let sign = int(c, &xs[0])?;
    let s = sign.to_u8().ok_or_else(|| Error::Overflow(if sign.is_negative() {
        "can't convert negative int to unsigned"
    } else { "out of range integral type conversion attempted" }.into()))?;
    let exp = int(c, &xs[2])?;
    Ok(Value::Expr(numbers::float_tuple(c.core, (s, man, exp, bc), prec, zero)))
}

fn rational_value(c: &Ctx<'_>, p: BigInt, q: BigInt) -> Result<Value> {
    Ok(Value::Expr(if q.is_zero() {
        c.core.special(if p.is_zero() { Special::NaN } else { Special::ComplexInfinity })
    } else { c.core.rational(p, q)? }))
}

pub fn numpy(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let floating = c.host.module_value("numpy", "floating", Value::None)?;
    if !c.host.instance_of(value, &floating)? {
        return c.sympify(&attr::call(c, value, "item", vec![])?);
    }
    let finfo = c.host.module_value("numpy", "finfo", Value::None)?;
    let info = c.host.call(&finfo, vec![value.clone()])?;
    let prec = numpy_precision(c.index(&c.host.get_attr(&info, "nmant")?, "nmant")?);
    for (name, special) in [("isposinf", Special::Infinity), ("isneginf", Special::NegativeInfinity), ("isnan", Special::NaN)] {
        let f = c.host.module_value("numpy", name, Value::None)?;
        if c.truthy(&c.host.call(&f, vec![value.clone()])?)? { return Ok(Value::Expr(c.core.special(special))); }
    }
    let ratio = attr::call(c, value, "as_integer_ratio", vec![])?;
    let p = c.host.item_object(c, &ratio, &Value::int(0))?;
    let q = c.host.item_object(c, &ratio, &Value::int(1))?;
    let value = rational_value(c, c.host.index_integer(&p)?.to_big(), c.host.index_integer(&q)?.to_big())?;
    from_value(c, &value, Prec::None, Prec::Value(prec))
}

pub fn from_value(c: &Ctx<'_>, value: &Value, dps: Prec, precision: Prec) -> Result<Value> {
    if let Some(s) = c.string_value(value) { return from_input(c, Input::Text(&s), dps, precision); }
    let primitive = c.host.primitive_scalar(value)?;
    let float = match primitive { Some(Value::Float(x)) => Some(x), _ => None };
    if let Value::Float(x) = value { return from_input(c, Input::Float(*x), dps, precision); }
    let is_int = match value { Value::Int(_) => true, Value::Bool(_) => false,
        _ => instance(c, value, "builtins", "int", "int")? && !instance(c, value, "builtins", "bool", "bool")? };
    from_input(c, Input::Object { value, float, integer: is_int }, dps, precision)
}

pub fn from_input(c: &Ctx<'_>, input: Input<'_>, dps: Prec, mut precision: Prec) -> Result<Value> {
    validate_precision(dps, precision)?;
    let argument = match input {
        Input::Text(s) => match normalize_literal(s)? {
            Literal::Text(s) => Argument::Text(s),
            Literal::Special(s) => return Ok(Value::Expr(c.core.special(s))),
        },
        Input::Float(x) => match classify_float(x) {
            FloatClass::Zero => Argument::Text("0".into()),
            FloatClass::Special(s) => return Ok(Value::Expr(c.core.special(s))),
            FloatClass::Finite => Argument::Float(x),
        },
        Input::Object { value, float, integer: int } => {
            if let Some(x) = float {
                match classify_float(x) {
                    FloatClass::Zero => Argument::Text("0".into()),
                    FloatClass::Special(s) => return Ok(Value::Expr(c.core.special(s))),
                    FloatClass::Finite if is_numpy(c, value)? => Argument::Other(numpy(c, value)?),
                    FloatClass::Finite => Argument::Float(x),
                }
            } else if int || integer(c, value)?.is_some() {
                Argument::Text(c.host.to_str(value)?)
            } else if c.host.basic_expr(value)?.is_some_and(|e| matches!(e.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN))) {
                return Ok(value.clone());
            } else if is_numpy(c, value)? {
                Argument::Other(numpy(c, value)?)
            } else if c.host.optional_attribute(value, "_mpf_")?.is_some() && !is_basic(c, value)? {
                if precision == Prec::None && dps == Prec::None {
                    let context = c.host.get_attr(value, "context")?;
                    precision = Prec::Value(c.index(&c.host.get_attr(&context, "prec")?, "prec")?);
                }
                Argument::Other(c.host.get_attr(value, "_mpf_")?)
            } else { Argument::Other(value.clone()) }
        }
    };
    finish_argument(c, argument, dps, precision)
}

pub fn finish_argument(c: &Ctx<'_>, argument: Argument, dps: Prec, precision: Prec) -> Result<Value> {
    let precision = match string_precision(dps, precision) {
        StringPrecision::Fixed(p) => p,
        mode => {
            let automatic = matches!(mode, StringPrecision::Automatic);
            match &argument {
                Argument::Text(s) => {
                    if let Some((mpf, prec)) = bela_core::number::decimal::infer_decimal_float(s, automatic)? {
                        return Ok(Value::Expr(c.core.float_mpf(mpf, prec, false)));
                    }
                    if automatic { return Err(decimal_unrecognized(s).into()); }
                }
                _ if automatic => return Err(null_precision_error().into()),
                Argument::Other(value) if is_float(c, value)? => return Ok(value.clone()),
                _ => {}
            }
            default_precision()
        }
    };
    let value = match argument {
        Argument::Float(x) => return Ok(Value::Expr(from_float(c.core, x, precision))),
        Argument::Text(s) => return Ok(Value::Expr(from_str(c.core, &s.replace('_', ""), precision)?)),
        Argument::Other(value) => value,
    };
    if matches!(value, Value::Float(_)) || instance(c, &value, "builtins", "float", "float")? {
        return Ok(Value::Expr(from_float(c.core, c.host.float(&value)?, precision)));
    }
    if c.host.exports_containers() && instance(c, &value, "decimal", "Decimal", "decimal.Decimal")? {
        if c.truthy(&attr::call(c, &value, "is_finite", vec![])?)? {
            return Ok(Value::Expr(from_str(c.core, &c.host.to_str(&value)?, precision)?));
        }
        if c.truthy(&attr::call(c, &value, "is_nan", vec![])?)? { return Ok(Value::Expr(c.core.special(Special::NaN))); }
        if c.truthy(&attr::call(c, &value, "is_infinite", vec![])?)? {
            let positive = c.truthy(&c.host.rich_compare(">", &value, &Value::int(0))?)?;
            return Ok(Value::Expr(c.core.special(if positive { Special::Infinity } else { Special::NegativeInfinity })));
        }
        return Err(decimal_unexpected(c.host.to_str(&value)?).into());
    }
    if let Some(xs) = tuple(c, &value)? && matches!(xs.len(), 3 | 4) {
        if let Some(h) = c.string_value(&xs[1]) {
            let man = hex_mantissa(&h)?;
            if xs.len() != 4 { return Err(Error::InvalidArgument("expected tuple of length 4, but got tuple of length 3".into()).into()); }
            return tuple_value(c, &Value::Tuple(vec![xs[0].clone(), Value::Int(man.into()), xs[2].clone(), xs[3].clone()]), precision, false);
        }
        if xs.len() == 4 { return tuple_value(c, &value, precision, true); }
        let exact = xs.iter().map(|v| c.host.exact_integer(v)).collect::<Result<Vec<_>>>()?;
        let well = exact.iter().all(Option::is_some) && exact[0].as_ref().is_some_and(|s| mpf_sign(&s.to_big()))
            && mpf_mantissa(&exact[1].as_ref().unwrap().to_big());
        if !well { return Err(malformed_mpf(c.host.repr(&value)?).into()); }
        let man = c.host.index_integer(&xs[1])?.to_big();
        return tuple_value(c, &Value::Tuple(vec![xs[0].clone(), xs[1].clone(), xs[2].clone(), Value::int(mantissa_bits(&man))]), precision, true);
    }
    if is_basic(c, &value)? {
        let data = if c.host.exports_containers() { attr::call(c, &value, "_as_mpf_val", vec![Value::int(precision)])? }
        else if let Some(e) = c.host.basic_expr(&value)? && let Some(m) = c.core.as_mpf_val(&e, precision) {
            Value::Tuple(vec![Value::int(m.sign.into()), Value::Int(m.man.into()), Value::Int(m.exp.to_big().into()), Value::int(m.bc)])
        } else { Value::None };
        if !data.is_none() && !c.host.same_object(&data, &Value::None) { return tuple_value(c, &data, precision, false); }
        return Err(cannot_mpf(c.host.repr(&value)?).into());
    }
    if c.host.exports_containers() && instance(c, &value, "fractions", "Fraction", "fractions.Fraction")? {
        let p = c.host.index_integer(&c.host.get_attr(&value, "numerator")?)?.to_big();
        let q = c.host.index_integer(&c.host.get_attr(&value, "denominator")?)?.to_big();
        return from_value(c, &rational_value(c, p, q)?, Prec::None, Prec::Value(precision));
    }
    let text = c.host.to_str(&value)?;
    from_input(c, Input::Text(&text), Prec::None, Prec::Value(precision))
}

fn prec(c: &Ctx<'_>, value: &Value) -> Result<Prec> {
    if value.is_none() || c.host.same_object(value, &Value::None) { Ok(Prec::None) }
    else if c.string_value(value).is_some_and(|s| s.is_empty()) { Ok(Prec::Null) }
    else { Ok(Prec::Value(c.index(&Value::Int(c.host.int(value)?), "precision")?)) }
}

pub static FLOAT_NEW: Op = Op::function(
    "Float.__new__", "sympy.core.numbers.Float.__new__",
    &[pos("cls", Ty::Any), pos("num", Ty::Any), opt("dps", Ty::Any, Lit::None), opt("precision", Ty::Any, Lit::None)], Ty::Any,
    |c, a| from_value(c, &a.value(1), prec(c, &a.value(2))?, prec(c, &a.value(3))?),
).borrow_objects();

crate::register_ops! { FLOAT_LITERAL, FLOAT_NEW }

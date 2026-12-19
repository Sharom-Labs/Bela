//! Float's epsilon comparison over existing scalar kernels and numeric protocols.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Compound, Error, Expr, Func, Number, Special};
use bela_mp::{Rnd, mpf};

pub static FLOAT_EPSILON_EQ: Op = Op::method(
    "Float.epsilon_eq",
    "sympy.core.numbers.Float.epsilon_eq",
    "Float",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("epsilon", Ty::Any, Lit::Str("1e-15")),
    ],
    Ty::Any,
    epsilon_eq,
);

fn literal(c: &Ctx<'_>, original: &str, automatic: bool) -> Result<Expr> {
    let given =
        original.trim_matches(|x: char| x.is_whitespace() || ('\x1c'..='\x1f').contains(&x));
    let s = given.replace(' ', "_").to_lowercase();
    if let Some(special) = match s.as_str() {
        "inf" | "+inf" => Some(Special::Infinity),
        "-inf" => Some(Special::NegativeInfinity),
        "nan" => Some(Special::NaN),
        _ => None,
    } {
        return Ok(c.core.special(special));
    }
    let invalid = || Error::InvalidArgument(format!("string-float not recognized: {given}"));
    let groups: Vec<_> = s.split('e').collect();
    if groups.len() > 2 {
        return Err(invalid().into());
    }
    let digits = |s: &str| {
        !s.is_empty()
            && s.split('_')
                .all(|part| !part.is_empty() && part.bytes().all(|x| x.is_ascii_digit()))
    };
    if groups.len() == 2 && !digits(groups[1].trim_start_matches(['+', '-'])) {
        return Err(invalid().into());
    }
    let mantissa = groups[0].strip_prefix(['+', '-']).unwrap_or(groups[0]);
    let parts: Vec<_> = mantissa.split('.').collect();
    if parts.len() > 2
        || parts.iter().all(|s| s.is_empty())
        || parts.iter().any(|s| !s.is_empty() && !digits(s))
    {
        return Err(invalid().into());
    }
    let raw_digits = mantissa.replace(['.', '_'], "");
    let mut dps = raw_digits.trim_start_matches('0').len().max(1) as i64;
    if !mantissa.contains('.') && groups.len() == 2 {
        let exponent = groups[1].replace('_', "").parse::<i64>().unwrap_or(0);
        dps = dps.max(dps.saturating_add(exponent));
    }
    let p = if automatic {
        bela_core::dps_to_prec(dps.max(15))
    } else {
        53
    };
    let m = mpf::from_str(&s.replace('_', ""), p, Rnd::Nearest).map_err(|_| invalid())?;
    Ok(c.core.float_mpf(m, p, false))
}

fn cannot(c: &Ctx<'_>, value: &Value) -> crate::error::NativeError {
    match c.host.repr(value) {
        Ok(text) => Error::Type(format!("cannot create mpf from {text}")).into(),
        Err(error) => error,
    }
}

fn tuple(c: &Ctx<'_>, xs: &[Value], precision: i64) -> Result<Expr> {
    if !matches!(xs.len(), 3 | 4) {
        return Err(cannot(c, &Value::Tuple(xs.to_vec())));
    }
    let int = |v: &Value| c.host.index_integer(v).map(|n| n.to_big());
    let sign = int(&xs[0])?;
    let text = c.host.str_arg(&xs[1]).or_else(|| {
        if let Value::Str(s) = &xs[1] {
            Some(s.to_string())
        } else {
            None
        }
    });
    let man = if let Some(s) = text {
        let s = s.strip_prefix("0x").unwrap_or(&s).trim_end_matches('L');
        num_bigint::BigInt::parse_bytes(s.as_bytes(), 16).ok_or_else(|| {
            Error::InvalidArgument(format!("invalid literal for int() with base 16: {s:?}"))
        })?
    } else {
        int(&xs[1])?
    };
    use num_traits::{Signed, ToPrimitive};
    if !matches!(sign.to_i64(), Some(0 | 1)) || man.is_negative() {
        return Err(Error::InvalidArgument(format!(
            "malformed mpf: {}",
            c.host.repr(&Value::Tuple(xs.to_vec()))?
        ))
        .into());
    }
    let exp = int(&xs[2])?;
    let bc = if xs.len() == 4 {
        int(&xs[3])?
            .to_i64()
            .ok_or_else(|| Error::Overflow("mpf bitcount overflow".into()))?
    } else {
        man.bits() as i64
    };
    let raw = mpf::Mpf::new(sign.to_u8().unwrap(), man, exp, bc);
    let normalized = if raw.man == num_bigint::BigInt::from(0) {
        raw
    } else {
        mpf::normalize(raw.sign, raw.man, raw.exp, raw.bc, precision, Rnd::Nearest)
    };
    Ok(c.core.float_mpf(normalized, precision, false))
}

/// The default-precision Float conversion needed by epsilon_eq, using data
/// conversion only (never the hosted Float mathematical constructor).
fn tolerance(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(text) = c.host.str_arg(v) {
        return literal(c, &text, true);
    }
    if matches!(v, Value::Foreign(_)) {
        if let Some(value) = c.host.primitive_value(v)? {
            return tolerance(c, &value);
        }
    }
    match v {
        Value::RuntimeObject(o) if super::tier1_poly_finish::is_mp(&o.class) => {
            if o.class != super::tier1_poly_finish::MPF {
                return Err(cannot(c, v));
            }
            let precision = c.index(&o.attribute("_context_prec")?, "prec")?;
            if let Value::Tuple(xs) = o.attribute("_mpf_")? {
                tuple(c, &xs, precision)
            } else {
                Err(cannot(c, v))
            }
        }
        Value::Str(s) => literal(c, s, true),
        Value::Float(x) => Ok(c
            .core
            .float_mpf(mpf::from_float(*x, 53, Rnd::Nearest), 53, false)),
        Value::Int(n) => literal(c, &n.to_string(), true),
        Value::Bool(b) => Err(Error::InvalidArgument(format!(
            "could not convert string to float: '{}'",
            if *b { "true" } else { "false" }
        ))
        .into()),
        Value::Tuple(xs) => tuple(c, xs, 53),
        _ => {
            if let Some(e) = c.host.basic_expr(v)? {
                if matches!(e.as_number(), Some(Number::Float(_))) {
                    return Ok(e);
                }
                if let Some(Number::Integer(n)) = e.as_number() {
                    return literal(c, &n.to_string(), true);
                }
                if matches!(
                    e.node(),
                    bela_core::Node::Special(
                        Special::Infinity | Special::NegativeInfinity | Special::NaN
                    )
                ) {
                    return Ok(e);
                }
                return c
                    .core
                    .as_mpf_val(&e, 53)
                    .map(|m| c.core.float_mpf(m, 53, false))
                    .ok_or_else(|| cannot(c, v));
            }
            if c.host.has_attr(v, "_mpf_") {
                let data = c.host.get_attr(v, "_mpf_")?;
                let data = c.host.primitive_value(&data)?.unwrap_or(data);
                let precision = if c.host.has_attr(v, "context") {
                    c.index(
                        &c.host.get_attr(&c.host.get_attr(v, "context")?, "prec")?,
                        "prec",
                    )?
                } else {
                    53
                };
                if let Value::Tuple(xs) = data {
                    return tuple(c, &xs, precision);
                }
            }
            if c.host.has_attr(v, "as_tuple") && c.host.has_attr(v, "is_finite") {
                let text = c.host.to_str(v)?;
                return literal(
                    c,
                    match text.as_str() {
                        "Infinity" => "inf",
                        "-Infinity" => "-inf",
                        "sNaN" => "nan",
                        _ => &text,
                    },
                    false,
                );
            }
            if let Some(value) = c.host.numeric_payload(v)? {
                return tolerance(c, &value);
            }
            if c.host.has_attr(v, "numerator") && c.host.has_attr(v, "denominator") {
                let p = c.host.index_integer(&c.host.get_attr(v, "numerator")?)?;
                let q = c.host.index_integer(&c.host.get_attr(v, "denominator")?)?;
                return tolerance(c, &Value::Expr(c.core.rational(p, q)?));
            }
            // Only NumPy's numeric-data conversion is needed here. Do not
            // invoke an arbitrary object's _sympy_ or __float__ callback:
            // Float's existing fallback reads its string, not those slots.
            if c.host.has_attr(v, "dtype") && c.host.has_attr(v, "item") {
                let e = c.sympify_expr(v)?;
                return tolerance(c, &Value::Expr(e));
            }
            if matches!(v, Value::Foreign(_)) {
                if let Ok(value) = literal(c, &c.host.to_str(v)?, false) {
                    return Ok(value);
                }
            }
            Err(cannot(c, v))
        }
    }
}

fn epsilon_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let diff = crate::raw_ops::binary(c, crate::Arith::Sub, &a.value(0), &a.value(1))?;
    let absolute = if let Some(value) = crate::raw_ops::operand(c, &diff, "__abs__")? {
        Value::Expr(c.core.func(Func::Abs, &[c.sympify_expr(&value)?])?)
    } else if let Some(method) = c.host.optional_attribute(&diff, "__abs__")? {
        c.host.call(&method, vec![])?
    } else {
        return Err(Error::Type(format!(
            "bad operand type for abs(): '{}'",
            c.host.type_name(&diff)
        ))
        .into());
    };
    let input = a.value(2);
    // Float(existing_float) preserves its instance, including subclass slots.
    let threshold = if c
        .host
        .basic_expr(&input)?
        .is_some_and(|e| matches!(e.as_number(), Some(Number::Float(_))))
    {
        input
    } else {
        Value::Expr(tolerance(c, &input)?)
    };
    if let (Some(left), Some(right)) = (
        crate::raw_ops::operand(c, &absolute, "__lt__")?,
        crate::raw_ops::operand(c, &threshold, "__gt__")?,
    ) {
        Ok(Value::Expr(c.core.relational(
            Compound::StrictLessThan,
            &c.sympify_expr(&left)?,
            &c.sympify_expr(&right)?,
        )?))
    } else {
        c.host.rich_compare("<", &absolute, &threshold)
    }
}
crate::register_ops! { FLOAT_EPSILON_EQ, }

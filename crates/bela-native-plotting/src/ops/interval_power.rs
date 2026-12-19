//! Interval power and endpoint/coercion policy over the existing interval engine.
//! Runtime numeric slots stay runtime slots; native floats use the canonical
//! CPython float-power owner, never symbolic Pow or a second float formula.
use super::tier1_intervals::{CLASS, decode, value};
use crate::object::{attr, compare, sort};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_plotting::intervalmath::{self as im, Interval};

fn as_float(c: &Ctx<'_>, v: &Value) -> Result<f64> {
    if let Value::Int(n) = v {
        return Ok(bela_core::number::python_float::from_integer(&n.to_big())?);
    }
    c.host.float(v)
}
pub fn ordered(c: &Ctx<'_>, a: &Value, b: &Value, valid: Option<bool>) -> Result<Interval> {
    let (start, end) = if sort::less(c, a, b)? { (a, b) } else { (b, a) };
    Ok(Interval {
        start: as_float(c, start)?,
        end: as_float(c, end)?,
        is_valid: valid,
    })
}
fn interval(c: &Ctx<'_>, v: &Value) -> Result<Option<Interval>> {
    match v {
        Value::RuntimeObject(o) if o.class == CLASS => Ok(Some(decode(c, o)?)),
        _ => c
            .host
            .object_snapshot(v, CLASS)?
            .map(|o| decode(c, &o))
            .transpose(),
    }
}
fn numeric(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(c.host.builtin_type_is(v, "int", false)? || c.host.builtin_type_is(v, "float", false)?)
}
fn negative(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    sort::less(c, v, &Value::int(0))
}
fn absolute(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if let Some(result) = c.host.unary_object("abs", v)? {
        return Ok(result);
    }
    if let Some(result) = crate::object::slot::unary(c, "abs", v)? {
        return Ok(result);
    }
    match v {
        Value::Float(x) => Ok(Value::Float(x.abs())),
        _ => {
            if negative(c, v)? {
                crate::raw_ops::negate(c, v)
            } else {
                Ok(v.clone())
            }
        }
    }
}
// PyO3 f64 extraction reads a float subclass's stored double; an integer
// subclass still runs __float__. This differs from float(v).
fn number(c: &Ctx<'_>, v: &Value) -> Result<f64> {
    if c.host.builtin_type_is(v, "float", false)?
        && let Some(Value::Float(x)) = c.host.numeric_payload(v)?
    {
        return Ok(x);
    }
    as_float(c, v)
}
fn parity(c: &Ctx<'_>, x: f64) -> Result<(bool, bool)> {
    let r = crate::object::base::call_global(
        c,
        "sympy_bela.sympy",
        "nsimplify",
        vec![c.host.float_value(x)?],
        vec![],
        |c, args| {
            let op = crate::method_dispatch::operation("nsimplify")
                .ok_or_else(|| Error::Unsupported("nsimplify operation".into()))?;
            op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
        },
    )?;
    let nd = attr::call(c, &r, "as_numer_denom", vec![])?;
    let even = |index| -> Result<bool> {
        let v = crate::object::slot::get_item(c, &nd, &Value::int(index))?;
        let r = c.host.rem_verbatim(c.core, &v, &Value::int(2))?;
        compare::equal(c, &r, &Value::int(0))
    };
    Ok((even(0)?, even(1)?))
}
// Complex results cannot be endpoints: retain their nominal kind until the
// source's comparison/conversion, *after* both power calls have completed.
// Runtime results retain the exact returned object, including user overrides.
enum Powered {
    Object(Value),
    Complex,
}
fn power_of(c: &Ctx<'_>, x: f64, p: &Value) -> Result<Powered> {
    if c.host.exports_containers() {
        return c
            .host
            .binary_object("**", &c.host.float_value(x)?, p)?
            .map(Powered::Object)
            .ok_or_else(|| Error::Unsupported("runtime float power".into()).into());
    }
    let result =
        bela_core::number::python_float_power::power(x, as_float(c, p)?).map_err(|e| match e {
            Error::ZeroDivision(_) => {
                Error::ZeroDivision("0.0 cannot be raised to a negative power".into())
            }
            other => other,
        })?;
    match result {
        bela_core::number::python_float_power::Output::Float(x) => {
            Ok(Powered::Object(Value::Float(x)))
        }
        bela_core::number::python_float_power::Output::Complex(_) => Ok(Powered::Complex),
    }
}
fn less(c: &Ctx<'_>, a: &Powered, b: &Powered) -> Result<bool> {
    match (a, b) {
        (Powered::Object(a), Powered::Object(b)) => sort::less(c, a, b),
        _ => {
            let kind = |v: &Powered| match v {
                Powered::Complex => "complex".to_owned(),
                Powered::Object(v) => c.host.type_name(v),
            };
            Err(Error::Type(format!(
                "'<' not supported between instances of '{}' and '{}'",
                kind(a),
                kind(b)
            ))
            .into())
        }
    }
}
fn greater(c: &Ctx<'_>, a: &Powered, b: &Powered) -> Result<bool> {
    match (a, b) {
        (Powered::Object(a), Powered::Object(b)) => c.truthy(&c.host.rich_compare(">", a, b)?),
        _ => less(c, b, a),
    }
}
fn negate(c: &Ctx<'_>, v: Powered) -> Result<Powered> {
    match v {
        Powered::Complex => Ok(Powered::Complex),
        Powered::Object(v) => Ok(Powered::Object(match c.host.unary_object("-", &v)? {
            Some(result) => result,
            None => crate::raw_ops::negate(c, &v)?,
        })),
    }
}
fn endpoints(c: &Ctx<'_>, a: Powered, b: Powered, valid: Option<bool>) -> Result<Interval> {
    let lt = less(c, &a, &b)?;
    let (Powered::Object(a), Powered::Object(b)) = (a, b) else {
        unreachable!("complex comparison raises")
    };
    let (start, end) = if lt { (a, b) } else { (b, a) };
    Ok(Interval {
        start: as_float(c, &start)?,
        end: as_float(c, &end)?,
        is_valid: valid,
    })
}
fn zero(c: &Ctx<'_>) -> Result<Powered> {
    Ok(Powered::Object(c.host.float_value(0.0)?))
}
fn power_int(c: &Ctx<'_>, i: &Interval, p: &Value) -> Result<Interval> {
    let p = c.host.int(p)?;
    let odd = !p.is_even();
    let p = Value::Int(p);
    if !odd && i.start < 0.0 && i.end > 0.0 {
        let (a, b) = (power_of(c, i.start, &p)?, power_of(c, i.end, &p)?);
        let end = if greater(c, &b, &a)? { b } else { a };
        return endpoints(c, zero(c)?, end, Some(true));
    }
    endpoints(
        c,
        power_of(c, i.start, &p)?,
        power_of(c, i.end, &p)?,
        Some(true),
    )
}
fn power_float(c: &Ctx<'_>, i: &Interval, p: f64) -> Result<Interval> {
    let (num_even, den_even) = parity(c, p)?;
    let pw = |x| power_of(c, x, &c.host.float_value(p)?);
    if num_even {
        let start = pw(i.start.abs())?;
        let end = pw(i.end.abs())?;
        if less(c, &start, &Powered::Object(Value::int(0)))? {
            let m = if greater(c, &end, &start)? {
                end
            } else {
                start
            };
            return endpoints(c, zero(c)?, m, Some(true));
        }
        endpoints(c, start, end, Some(true))
    } else if den_even {
        if i.end < 0.0 {
            Ok(Interval::everything(Some(false)))
        } else if i.start < 0.0 {
            endpoints(c, zero(c)?, pw(i.end)?, None)
        } else {
            endpoints(c, pw(i.start)?, pw(i.end)?, Some(true))
        }
    } else {
        let start = if i.start < 0.0 {
            negate(c, pw(i.start.abs())?)?
        } else {
            pw(i.start)?
        };
        let end = if i.end < 0.0 {
            negate(c, pw(i.end.abs())?)?
        } else {
            pw(i.end)?
        };
        endpoints(c, start, end, i.is_valid)
    }
}
pub fn power(c: &Ctx<'_>, i: &Interval, other: &Value) -> Result<Option<Interval>> {
    if i.is_valid != Some(true) {
        return Ok(Some(i.clone()));
    }
    if let Some(other) = interval(c, other)? {
        let l = im::functions::log_with(i, f64::ln);
        return Ok(Some(im::functions::exp(&other.mul(&l))));
    }
    if !numeric(c, other)? {
        return Ok(None);
    }
    if negative(c, other)? {
        let p = power(c, i, &absolute(c, other)?)?.expect("number power");
        return Ok(Some(
            Interval::point(1.0)
                .div(&p)
                .map_err(|e| Error::ZeroDivision(e.0.into()))?,
        ));
    }
    if c.host.builtin_type_is(other, "int", false)? || number(c, other)?.fract() == 0.0 {
        power_int(c, i, other).map(Some)
    } else {
        power_float(c, i, number(c, other)?).map(Some)
    }
}
pub fn reflected(c: &Ctx<'_>, i: &Interval, other: &Value) -> Result<Option<Interval>> {
    if numeric(c, other)? {
        if i.is_valid != Some(true) {
            return Ok(Some(i.clone()));
        }
        if negative(c, other)? {
            if i.end - i.start > 0.0 {
                return Ok(Some(Interval::everything(Some(false))));
            }
            let (_, den_even) = parity(c, i.start)?;
            if den_even {
                return Ok(Some(Interval::everything(Some(false))));
            }
            let s = negate(
                c,
                power_of(
                    c,
                    number(c, &absolute(c, other)?)?,
                    &c.host.float_value(i.start)?,
                )?,
            )?;
            // The same runtime result is supplied twice, not a second power call.
            return match s {
                Powered::Object(s) => ordered(c, &s, &s, Some(true)).map(Some),
                Powered::Complex => Err(Error::Type(
                    "'<' not supported between instances of 'complex' and 'complex'".into(),
                )
                .into()),
            };
        }
        let base = number(c, other)?;
        return endpoints(
            c,
            power_of(c, base, &c.host.float_value(i.start)?)?,
            power_of(c, base, &c.host.float_value(i.end)?)?,
            Some(true),
        )
        .map(Some);
    }
    if let Some(base) = interval(c, other)? {
        return power(c, &base, &value(i.clone()));
    }
    Ok(None)
}
fn apply(c: &Ctx<'_>, a: &Args, reflected_: bool) -> Result<Value> {
    let i = interval(c, &a.value(0))?.ok_or_else(|| Error::Type("expected interval".into()))?;
    let result = if reflected_ {
        reflected(c, &i, &a.value(1))?
    } else {
        power(c, &i, &a.value(1))?
    };
    Ok(result.map_or(Value::NotImplemented, value))
}
static ORDERED: Op = Op::function(
    "slim_pl1_interval_from_objects",
    "sympy_bela._runtime.slim_pl1_interval_from_objects",
    &[
        pos("start", Ty::Any),
        pos("end", Ty::Any),
        opt("is_valid", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        let valid = a.value(2);
        let valid = if c.host.same_object(&valid, &Value::None) {
            None
        } else {
            Some(c.truthy(&valid).unwrap_or(true))
        };
        ordered(c, &a.value(0), &a.value(1), valid).map(value)
    },
)
.borrow_objects();
static POWER: Op = Op::function(
    "slim_pl1_interval_power",
    "sympy_bela._runtime.slim_pl1_interval_power",
    &[pos("interval", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| apply(c, a, false),
)
.borrow_objects();
static REFLECTED: Op = Op::function(
    "slim_pl1_interval_reflected_power",
    "sympy_bela._runtime.slim_pl1_interval_reflected_power",
    &[pos("interval", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| apply(c, a, true),
)
.borrow_objects();
crate::register_ops! { ORDERED, POWER, REFLECTED }

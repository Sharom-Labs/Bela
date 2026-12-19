//! Elementary interval functions over the existing plotting-engine kernels.
use crate::op::{Op, Ty, pos};
use crate::runtime_object::RuntimeObject;
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_plotting::intervalmath::{
    Interval,
    functions::{self as f, Arg},
};

pub const CLASS: &str = "sympy.plotting.intervalmath.interval_arithmetic.interval";

static REPR: crate::runtime_object::Repr = crate::runtime_object::Repr {
    class: CLASS,
    repr: |object| {
        Ok(decode(
            &Ctx::new(bela_core::Context::global(), &crate::NativeHost),
            object,
        )?
        .repr())
    },
};
crate::register_runtime_object_reprs! { REPR }

/// Mechanical endpoint/validity decoding shared with the named-field codec.
pub fn decode(c: &Ctx<'_>, object: &RuntimeObject) -> Result<Interval> {
    let valid = object.attribute("is_valid")?;
    Ok(Interval {
        start: c.host.float(&object.attribute("start")?)?,
        end: c.host.float(&object.attribute("end")?)?,
        is_valid: if valid.is_none() {
            None
        } else {
            Some(c.truthy(&valid)?)
        },
    })
}
/// A fresh interval result with ordinary Python str/repr and typed fields.
pub fn value(interval: Interval) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: CLASS.into(),
        fields: vec![
            ("start".into(), Value::Float(interval.start)),
            ("end".into(), Value::Float(interval.end)),
            (
                "is_valid".into(),
                interval.is_valid.map(Value::Bool).unwrap_or(Value::None),
            ),
        ],
        text: Some(interval.str()),
        original: None,
    }))
}
fn arg(c: &Ctx<'_>, v: &Value) -> Result<Option<Arg>> {
    if matches!(v, Value::Int(_) | Value::Float(_) | Value::Bool(_)) {
        return Ok(Some(Arg::Num(c.host.float(v)?)));
    }
    if matches!(v, Value::Foreign(_))
        && (c
            .host
            .instance_of(v, &Value::Class("builtins.int".into()))?
            || c.host
                .instance_of(v, &Value::Class("builtins.float".into()))?)
    {
        return Ok(Some(Arg::Num(c.host.float(v)?)));
    }
    let object = match v {
        Value::RuntimeObject(o) if o.class == CLASS => Some(o.clone()),
        _ => c.host.object_snapshot(v, CLASS)?,
    };
    object.map(|o| decode(c, &o).map(Arg::Iv)).transpose()
}
fn apply(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let Some(arg) = arg(c, &a.value(0))? else {
        return match name {
            "asin" | "acos" => Ok(Value::None),
            "ceil" | "floor" | "acosh" | "atanh" => {
                Ok(Value::Class("builtins.NotImplementedError".into()))
            }
            _ => Err(bela_core::Error::NotImplemented(String::new()).into()),
        };
    };
    let mut interval = match name {
        "Abs" => f::abs(&arg),
        "acos" => f::arc(&arg, f64::acos),
        "asin" => f::arc(&arg, f64::asin),
        "atan" => f::monotone(&arg, f64::atan),
        "ceil" => f::step(&arg, f64::ceil),
        "floor" => f::step(&arg, f64::floor),
        "exp" => f::monotone(&arg, f64::exp),
        "log" => f::log_like(&arg, f64::ln),
        "log10" => f::log_like(&arg, f64::log10),
        "sinh" => f::monotone(&arg, f64::sinh),
        "sin" => f::sin(&arg).map_err(|e| bela_core::Error::ZeroDivision(e.0.into()))?,
        "cos" => f::cos(&arg).map_err(|e| bela_core::Error::ZeroDivision(e.0.into()))?,
        "sqrt" => f::sqrt(&arg),
        "acosh" => f::acosh(&arg),
        "atanh" => f::atanh(&arg),
        "cosh" => f::cosh(&arg),
        _ => unreachable!(),
    };
    if matches!(a.value(0), Value::Bool(_)) {
        // NumPy selects its binary16 ufunc loop for boolean scalar inputs.
        // These unary results are zero, nonfinite, or ordinary normal half
        // values (the finite magnitude is at most exp(1)); round their ten
        // fraction bits without introducing another floating-point crate.
        let round = |x: f64| {
            if x == 0.0 || !x.is_finite() {
                return x;
            }
            let exponent = ((x.abs().to_bits() >> 52) & 0x7ff) as i32 - 1023;
            let unit = 2.0_f64.powi(exponent - 10);
            (x / unit).round_ties_even() * unit
        };
        interval.start = round(interval.start);
        interval.end = round(interval.end);
    }
    Ok(value(interval))
}
macro_rules! operation {
    ($id:ident, $kernel:ident, $short:literal) => {
        pub static $id: Op = Op::function(
            concat!("intervalmath.", $short),
            concat!("sympy.plotting.intervalmath.lib_interval.", $short),
            &[pos("x", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .bind_policy(crate::op::BindPolicy {
            diagnostic_name: Some($short),
        });
        fn $kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
            apply(c, a, $short)
        }
    };
}
operation!(ABS, abs, "Abs");
operation!(ACOS, acos, "acos");
operation!(ASIN, asin, "asin");
operation!(ATAN, atan, "atan");
operation!(CEIL, ceil, "ceil");
operation!(EXP, exp, "exp");
operation!(FLOOR, floor, "floor");
operation!(LOG, log, "log");
operation!(LOG10, log10, "log10");
operation!(SINH, sinh, "sinh");
crate::register_ops! {
    ABS,
    ACOS,
    ASIN,
    ATAN,
    CEIL,
    EXP,
    FLOOR,
    LOG,
    LOG10,
    SINH,
    SIN,
    COS,
    SQRT,
    ACOSH,
    ATANH,
    COSH,
}

operation!(SIN, sin, "sin");

operation!(COS, cos, "cos");

operation!(SQRT, sqrt, "sqrt");

operation!(ACOSH, acosh, "acosh");

operation!(ATANH, atanh, "atanh");

operation!(COSH, cosh, "cosh");

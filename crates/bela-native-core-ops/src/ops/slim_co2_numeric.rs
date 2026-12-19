//! Numeric decomposition and decimal-magnitude policy; scalar conversion
//! adapters keep their direct number/IntegerConversionHost fast paths.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::attr;
use crate::op::{Lit, Ty, kwonly, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Special};
crate::register_ops! { PARTS, MAG, EVALF_OBJECT, }
pub static PARTS: Op = Op::function(
    "_numeric_parts",
    "sympy_bela._runtime.co2.core.expr._numeric_parts",
    &[pos("e", Ty::Any), kwonly("_number", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| numeric_parts(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static MAG: Op = Op::function(
    "_mag",
    "sympy_bela._runtime.co2.core.expr._mag",
    &[pos("x", Ty::Any), kwonly("_resolve", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| mag(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
fn number(c: &Ctx<'_>) -> Result<Value> {
    c.host.module_value(
        "sympy.core.numbers",
        "Number",
        Value::Class("Number".into()),
    )
}
fn special(c: &Ctx<'_>, value: Special) -> Value {
    Value::Expr(c.core.special(value))
}
pub fn numeric_parts(c: &Ctx<'_>, value: &Value, number_class: &Value) -> Result<Value> {
    let class = if nil(c, &number_class) {
        number(c)?
    } else {
        number_class.clone()
    };
    if c.host.instance_of(value, &class)? {
        if c.host.float(value)?.is_nan() {
            return Ok(Value::Tuple(vec![
                special(c, Special::NaN),
                special(c, Special::NaN),
            ]));
        }
        return Ok(Value::Tuple(vec![
            value.clone(),
            Value::Expr(c.core.int(0)),
        ]));
    }
    if c.host
        .same_object(value, &special(c, Special::ImaginaryUnit))
    {
        return Ok(Value::Tuple(vec![
            Value::Expr(c.core.int(0)),
            Value::Expr(c.core.int(1)),
        ]));
    }
    if c.host
        .same_object(value, &special(c, Special::ComplexInfinity))
    {
        return Ok(Value::Tuple(vec![
            special(c, Special::NaN),
            special(c, Special::NaN),
        ]));
    }
    if c.truthy(&attr::get(c, value, "is_number")?)? {
        let result = attr::call(c, value, "as_real_imag", vec![])?;
        let values = items(c, &result)?;
        if values.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "expected tuple of length 2, but got tuple of length {}",
                values.len()
            ))
            .into());
        }
        if c.host.instance_of(&values[0], &class)? && c.host.instance_of(&values[1], &class)? {
            return Ok(Value::Tuple(values));
        }
    }
    Err(Error::Type("Cannot convert expression to float".into()).into())
}
fn math(c: &Ctx<'_>, name: &str, input: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_function("math", name, vec![input], vec![]);
    }
    let x = c.host.float(&input)?;
    match name {
        "log10" if x <= 0.0 => Err(Error::InvalidArgument("math domain error".into()).into()),
        "log10" => Ok(Value::Float(x.log10())),
        "log" => Ok(Value::Float(x.ln())),
        "ceil" if x.is_nan() => {
            Err(Error::InvalidArgument("cannot convert float NaN to integer".into()).into())
        }
        "ceil" if !x.is_finite() => {
            Err(Error::Overflow("cannot convert float infinity to integer".into()).into())
        }
        "ceil" => Ok(Value::Expr(super::slim_co1_numbers::integer(
            c,
            &Value::Float(x.ceil()),
        )?)),
        _ => Err(Error::Unsupported(format!("math.{name}")).into()),
    }
}
fn evaluate_number(c: &Ctx<'_>, input: &Value, digits: i64) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, input, "n", vec![Value::int(digits)]);
    }
    let op = crate::ops::find("N").expect("shared numerical evaluator");
    op.run(
        c,
        &crate::bind(
            op,
            vec![input.clone(), Value::int(digits)],
            std::iter::empty::<(&str, Value)>(),
        )?,
    )
}
pub fn mag(c: &Ctx<'_>, input: &Value, resolver: &Value) -> Result<Value> {
    let positive = if c.host.exports_containers() {
        let evaluated = attr::call(c, input, "n", vec![])?;
        let absolute = resolve(c, resolver, "abs", "builtins", Value::Builtin("abs"))?;
        c.host.call_object(&absolute, vec![evaluated])?
    } else {
        let evaluated = evaluate_number(c, input, 15)?;
        Value::Expr(
            c.core
                .func(bela_core::Func::Abs, &[c.convert(&evaluated)?])?,
        )
    };
    if !c.truthy(&positive)? {
        return Ok(Value::Expr(c.core.int(0)));
    }
    let ceil = if c.host.exports_containers() {
        Some(resolve(
            c,
            resolver,
            "ceil",
            "math",
            Value::Builtin("ceil"),
        )?)
    } else {
        None
    };
    let do_ceil = |value| match &ceil {
        Some(ceil) => c.host.call_object(ceil, vec![value]),
        None => math(c, "ceil", value),
    };
    let log10 = if c.host.exports_containers() {
        let function = resolve(c, resolver, "log10", "math", Value::Builtin("log10"))?;
        c.host.call_object(&function, vec![positive.clone()])
    } else {
        math(c, "log10", positive.clone())
    };
    let digits = match log10.and_then(do_ceil) {
        Ok(digits) => digits,
        Err(e)
            if c.host.is_value_error(&e) || crate::exception_class(&e) == Some("OverflowError") =>
        {
            let log = resolve(
                c,
                resolver,
                "sympy_log",
                "sympy.functions.elementary.exponential",
                Value::Class("log".into()),
            )?;
            let logarithm = if c.host.exports_containers() {
                c.host.call_object(&log, vec![positive.clone()])?
            } else {
                Value::Expr(
                    c.core
                        .func(bela_core::Func::Log, &[c.convert(&positive)?])?,
                )
            };
            let logarithm = evaluate_number(c, &logarithm, 53)?;
            let numerator = if c.host.exports_containers() {
                c.host
                    .call_object(&Value::Builtin("float"), vec![logarithm])?
            } else {
                Value::Float(c.host.float(&logarithm)?)
            };
            let denominator = if c.host.exports_containers() {
                let function = resolve(c, resolver, "math_log", "math", Value::Builtin("log"))?;
                c.host.call_object(&function, vec![Value::int(10)])?
            } else {
                math(c, "log", Value::int(10))?
            };
            do_ceil(super::slim_co2_assumptions::binary(
                c,
                "/",
                &numerator,
                &denominator,
            )?)?
        }
        Err(e) => return Err(e),
    };
    let mut digits = c.index(&digits, "digits")?;
    let integer = resolve(
        c,
        resolver,
        "Integer",
        "sympy.core.numbers",
        Value::Class("Integer".into()),
    )?;
    let ten = if c.host.exports_containers() {
        c.host.call_object(&integer, vec![Value::int(10)])?
    } else {
        Value::Expr(c.core.int(10))
    };
    let power = super::slim_co2_assumptions::binary(c, "**", &ten, &Value::int(digits))?;
    if c.truthy(&c.host.rich_compare(
        ">=",
        &super::slim_co2_assumptions::binary(c, "/", &positive, &power)?,
        &Value::int(1),
    )?)? {
        digits += 1;
    }
    Ok(Value::Expr(c.core.int(digits)))
}
fn resolve(
    c: &Ctx<'_>,
    resolver: &Value,
    name: &str,
    module: &str,
    native: Value,
) -> Result<Value> {
    if !nil(c, &resolver) {
        return c.host.call_object(resolver, vec![Value::str(name)]);
    }
    let name = match name {
        "sympy_log" | "math_log" => "log",
        name => name,
    };
    c.host.module_value(module, name, native)
}

pub static EVALF_OBJECT: Op = Op::function(
    "_core_evalf_object",
    "sympy_bela._runtime.co2.core.evalf.EvalfMixin.evalf",
    &[
        pos("e", Ty::Any),
        crate::op::varargs("args", Ty::Any),
        kwonly("_resolve", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| Ok(evalf_object(c, &a.value(0), &a.varargs, &a.value(2))?.unwrap_or(Value::None)),
)
.borrow_objects();
pub fn evalf_object(
    c: &Ctx<'_>,
    e: &Value,
    args: &[Value],
    resolver: &Value,
) -> Result<Option<Value>> {
    let [n, subs, maxn, chop, strict, quad, verbose] = args else {
        return Ok(None);
    };
    if c.host.optional_attribute(e, "_eval_evalf")?.is_none() {
        return Ok(None);
    }
    let n = if nil(c, &n) {
        Value::Expr(c.core.int(15))
    } else {
        n.clone()
    };
    let value = if c.host.optional_attribute(e, "subs")?.is_some() && !nil(c, &subs) {
        attr::call(c, e, "subs", vec![subs.clone()])?
    } else {
        e.clone()
    };
    let digits = c
        .host
        .call_object(&Value::Builtin("int"), vec![n.clone()])?;
    let prec = bela_core::dps_to_prec(c.index(&digits, "n")?);
    let value = attr::call(c, &value, "_eval_evalf", vec![Value::int(prec)])?;
    if nil(c, &value) {
        return Ok(Some(e.clone()));
    }
    if !c.truthy(&attr::get(c, &value, "is_number")?)?
        || !c.host.instance_of(
            &value,
            &resolve(
                c,
                resolver,
                "Basic",
                "sympy.core.basic",
                Value::Class("Basic".into()),
            )?,
        )?
    {
        return Ok(Some(value));
    }
    attr::call_kw(
        c,
        &value,
        "evalf",
        vec![n],
        vec![
            ("maxn".into(), maxn.clone()),
            ("chop".into(), chop.clone()),
            ("strict".into(), strict.clone()),
            ("quad".into(), quad.clone()),
            ("verbose".into(), verbose.clone()),
        ],
    )
    .map(Some)
}

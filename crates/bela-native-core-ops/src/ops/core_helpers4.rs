use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::{NativeError, Result},
    op::{Lit, Op, Ty, opt, pos, varargs},
};
use num_bigint::BigInt;
use bela_core::{Error, Integer, Number};
fn ve(s: impl Into<String>) -> NativeError {
    Error::InvalidArgument(s.into()).into()
}
fn vi(n: BigInt) -> Value {
    Value::Int(Integer::from_big(n))
}
fn ai(c: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    crate::integer_input::as_int(c, v)
}

fn igcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varargs.len() < 2 {
        return Err(Error::Type(format!(
            "igcd() takes at least 2 arguments ({} given)",
            a.varargs.len()
        ))
        .into());
    }
    let mut g = Integer::ZERO;
    for v in &a.varargs {
        let n = match v {
            Value::Int(i) => i.clone(),
            Value::Expr(e) if e.as_number().and_then(Number::as_integer).is_some() => {
                e.as_number().and_then(Number::as_integer).unwrap().clone()
            }
            _ => Integer::from_big(ai(c, v)?),
        };
        g = g.gcd(&n);
    }
    Ok(Value::Int(g))
}

fn comp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut x = a.value(0);
    let mut y = a.value(1);
    let t = a.value(2);
    if c.string_value(&y).is_some() {
        if !c
            .strict_sympify(&x)
            .is_ok_and(|e| c.core.comp_is_number(&e))
        {
            return Err(ve("when z2 is a str z1 must be a Number"));
        }
        return Ok(Value::Bool(c.host.to_str(&x)? == c.host.to_str(&y)?));
    }
    if !c.host.truthy(&x)? {
        std::mem::swap(&mut x, &mut y);
    }
    if !c.host.truthy(&x)? {
        return Ok(Value::Bool(true));
    }
    if c.string_value(&t).is_some_and(|s| s.is_empty()) {
        return Ok(Value::Bool(c.host.to_str(&x)? == c.host.to_str(&y)?));
    }
    let (x, y) = (c.strict_sympify(&x)?, c.strict_sympify(&y)?);
    if t.is_none() {
        return Ok(Value::Bool(c.core.comp(&x, &y)?));
    }
    let diff = c.core.func(bela_core::Func::Abs, &[c.core.sub(&x, &y)?])?;
    let magnitude = c.core.func(bela_core::Func::Abs, &[x])?;
    let difference = if c.host.truthy(&Value::Expr(y))?
        && c.host
            .compare(">", &Value::Expr(magnitude.clone()), &Value::int(1))?
    {
        c.core.div(&diff, &magnitude)?
    } else {
        diff
    };
    c.host.rich_compare("<=", &Value::Expr(difference), &t)
}

fn number_parts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_core::bela_mp::mpf as mp;
    let v = a.value(0);
    // The precision is returned as given (a Python int past a machine word
    // too); rounding reads it clamped.
    let given = c.host.int(&a.value(1))?;
    let p = given.to_i64().unwrap_or(i64::MAX);
    let number = if let Value::Expr(e) = &v {
        e.as_number()
    } else {
        None
    };
    let m = match (a.op.name, number) {
        ("evalf_float", Some(Number::Float(f))) => f.mpf().clone(),
        ("evalf_integer", Some(n)) if n.as_fraction().is_some() => {
            mp::from_int(n.as_fraction().unwrap().0.to_big(), p, mp::ROUND_FAST)
        }
        ("evalf_rational", Some(n)) if n.as_fraction().is_some() => {
            let (n, d) = n.as_fraction().unwrap();
            mp::from_rational(&n.to_big(), &d.to_big(), p, mp::ROUND_FAST).unwrap()
        }
        _ => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '{}'",
                c.host.type_name(&v),
                if a.op.name == "evalf_float" {
                    "_mpf_"
                } else {
                    "p"
                }
            ))
            .into());
        }
    };
    let m = Value::Tuple(vec![
        Value::int(m.sign.into()),
        vi(m.man),
        vi(m.exp.into()),
        Value::int(m.bc),
    ]);
    Ok(Value::Tuple(vec![
        m,
        Value::None,
        Value::Int(given),
        Value::None,
    ]))
}

pub static H0: Op = Op::function(
    "igcd",
    "sympy.core.intfunc.igcd",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    igcd,
);

pub static H13: Op = Op::function(
    "comp",
    "sympy.core.numbers.comp",
    &[
        pos("z1", Ty::Any),
        pos("z2", Ty::Any),
        opt("tol", Ty::Any, Lit::None),
    ],
    Ty::Any,
    comp,
);

pub static H25: Op = Op::function(
    "evalf_integer",
    "sympy.core.evalf.evalf_integer",
    &[
        pos("expr", Ty::Any),
        pos("prec", Ty::Any),
        pos("options", Ty::Any),
    ],
    Ty::Any,
    number_parts,
);

pub static H26: Op = Op::function(
    "evalf_rational",
    "sympy.core.evalf.evalf_rational",
    &[
        pos("expr", Ty::Any),
        pos("prec", Ty::Any),
        pos("options", Ty::Any),
    ],
    Ty::Any,
    number_parts,
);

pub static H27: Op = Op::function(
    "evalf_float",
    "sympy.core.evalf.evalf_float",
    &[
        pos("expr", Ty::Any),
        pos("prec", Ty::Any),
        pos("options", Ty::Any),
    ],
    Ty::Any,
    number_parts,
);

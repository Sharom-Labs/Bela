//! Raw evalf parts and integer parts over the existing numerical engine.
use crate::context::{Items, SympifyOptions};
pub use crate::error::evalf_error as error;
use crate::object::{copy, dict};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Chop, Error, EvalfDictOptions, EvalfParts, EvalfQuad, Special};
use bela_mp::mpf::{self, Mpf};

pub static EVALF: Op = Op::function(
    "evalf",
    "sympy.core.evalf.evalf",
    &[
        pos("x", Ty::Any),
        pos("prec", Ty::Int),
        pos("options", Ty::Any),
    ],
    Ty::Any,
    evalf,
)
.borrow_objects();
pub static GET_INTEGER_PART: Op = Op::function(
    "get_integer_part",
    "sympy.core.evalf.get_integer_part",
    &[
        pos("expr", Ty::Any),
        pos("no", Ty::Int),
        pos("options", Ty::Any),
        opt("return_ints", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    get_integer_part,
)
.borrow_objects();

fn none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
fn integer(v: num_bigint::BigInt) -> Value {
    Value::Int(bela_core::Integer::from_big(v))
}
fn mpf(m: &Option<Mpf>) -> Value {
    m.as_ref().map_or(Value::None, |m| {
        Value::Tuple(vec![
            Value::int(i64::from(m.sign)),
            integer(m.man.clone()),
            integer(m.exp.to_big()),
            Value::int(m.bc),
        ])
    })
}
fn accuracy(a: Option<i64>) -> Value {
    match a {
        None => Value::None,
        Some(a) if a >= 1 << 60 => Value::Float(f64::INFINITY),
        Some(a) => Value::int(a),
    }
}
pub fn parts(p: &EvalfParts) -> Value {
    Value::Tuple(vec![
        mpf(&p.re),
        mpf(&p.im),
        accuracy(p.re_acc),
        accuracy(p.im_acc),
    ])
}
fn dictionary(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    let v = copy::adopt_snapshot(c, v.clone())?;
    if !c
        .host
        .instance_of(&v, &Value::Class("builtins.dict".into()))?
    {
        return Err(Error::Type(format!(
            "'{}' object cannot be converted to 'PyDict'",
            c.host.type_name(&v)
        ))
        .into());
    }
    if let Some(state) = dict::of(&v) {
        return dict::items(c, &state);
    }
    match c.host.items(&v)? {
        Some(Items::Mapping(items)) => Ok(items),
        _ => Err(Error::Type("expected a dict".into()).into()),
    }
}
pub fn options(c: &Ctx<'_>, v: &Value) -> Result<EvalfDictOptions> {
    let mut result = EvalfDictOptions::default();
    if none(c, v) {
        return Ok(result);
    }
    let pairs = dictionary(c, v)?;
    let get = |key: &str| -> Result<Option<Value>> {
        let key = Value::str(key);
        let hash = c.host.hash_value(&key)?;
        for (k, v) in &pairs {
            if hash == c.host.hash_value(k)?
                && (c.host.same_object(&key, k) || c.host.eq(k, &key)?)
            {
                return Ok(Some(v.clone()));
            }
        }
        Ok(None)
    };
    if let Some(v) = get("maxprec")? {
        result.maxprec = Some(c.index(&v, "maxprec")?);
    }
    if let Some(v) = get("chop")? {
        result.chop = if c
            .host
            .instance_of(&v, &Value::Class("builtins.bool".into()))?
        {
            c.truthy(&v)?.then_some(Chop::On)
        } else if none(c, &v) {
            None
        } else {
            Some(Chop::Tol(c.host.float(&v)?))
        };
    }
    if let Some(v) = get("strict")? {
        result.strict = c.truthy(&v)?;
    }
    if let Some(v) = get("quad")? {
        result.quad_osc = !none(c, &v) && c.host.eq(&v, &Value::str("osc"))?;
    }
    if let Some(v) = get("subs")?
        && !none(c, &v)
    {
        result.subs = Some(
            dictionary(c, &v)?
                .iter()
                .map(|(k, v)| Ok((c.sympify_expr(k)?, c.sympify_expr(v)?)))
                .collect::<Result<_>>()?,
        );
    }
    Ok(result)
}
pub fn strict(c: &Ctx<'_>, v: &Value) -> Result<bela_core::Expr> {
    let value = c.host.sympify_with(
        c.core,
        v,
        &SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )?;
    c.convert(&value)
}
fn evalf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = strict(c, &a.value(0))?;
    let opts = options(c, &a.value(2))?;
    Ok(
        match c.core.evalf_parts(&x, a.int(c, 1)?, &opts).map_err(error)? {
            EvalfQuad::Zoo => Value::Expr(c.core.special(Special::ComplexInfinity)),
            EvalfQuad::Parts(p) => parts(&p),
        },
    )
}
fn get_integer_part(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = strict(c, &a.value(0))?;
    let opts = options(c, &a.value(2))?;
    let p = c
        .core
        .get_integer_part_parts(&expr, a.int(c, 1)?, &opts)
        .map_err(error)?;
    if !a.truthy(c, 3)? {
        return Ok(parts(&p));
    }
    let int = |m: &Option<Mpf>| -> Result<Value> {
        Ok(integer(match m {
            None => 0.into(),
            Some(m) => mpf::to_int(m, None)
                .map_err(|_| Error::InvalidArgument("cannot convert to int".into()))?,
        }))
    };
    Ok(Value::Tuple(vec![int(&p.re)?, int(&p.im)?]))
}
crate::register_ops! { EVALF, GET_INTEGER_PART, }

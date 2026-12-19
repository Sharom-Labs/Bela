//! Generating-function transformations and convolution in the caller's context.

use crate::object::{base, callable, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use num_bigint::BigInt;
use num_traits::{One, Zero};

pub const MODULE: &str = "sympy.concrete.guess";

pub static GUESS_GENERATING_FUNCTION: Op = Op::function(
    "guess_generating_function",
    "sympy.concrete.guess.guess_generating_function",
    &[
        pos("v", Ty::Any),
        opt("X", Ty::Any, Lit::Captured(MODULE, "_default_x")),
        opt("types", Ty::Any, Lit::Captured(MODULE, "_default_types")),
        opt("maxsqrtn", Ty::Any, Lit::Int(2)),
    ],
    Ty::Any,
    guess_generating_function,
)
.source_defaults(&[("X", "x"), ("types", "['all']")])
.borrow_objects();

pub fn sequence(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}
pub fn item(c: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    let index = Value::int_u64(i as u64);
    if matches!(
        v,
        Value::List(_) | Value::Tuple(_) | Value::Str(_) | Value::Bytes(_)
    ) {
        return crate::indexed::item(c, v, &index);
    }
    slot::get_item(c, v, &index)
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &a, &b)
}
pub fn power(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    if let Some(value) = slot::binary(c, "**", &a, &b)? {
        return Ok(value);
    }
    if c.host.exports_containers() {
        let operator = base::global_value(c, "operator", "pow", Value::None)?;
        return c.host.call_kw_preserving(&operator, vec![a, b], vec![]);
    }
    Ok(Value::Expr(
        c.core.pow(&c.sympify_expr(&a)?, &c.sympify_expr(&b)?)?,
    ))
}
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let fallback = if matches!(name, "Integer" | "Rational" | "exp") {
        Value::Class(name.into())
    } else {
        Value::Builtin(name)
    };
    base::global_value(c, MODULE, name, fallback)
}
pub fn invoke(
    c: &Ctx<'_>,
    function: Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(result) = callable::call(c, &function, &args, &kwargs)
    {
        return result;
    }
    if !c.host.exports_containers() {
        if let Value::Class(name) = &function {
            match name.as_ref() {
                "Integer" => return Ok(Value::Expr(c.core.integer(c.host.int(&args[0])?))),
                "Rational" => {
                    return Ok(Value::Expr(
                        c.core
                            .rational(c.host.int(&args[0])?, c.host.int(&args[1])?)?,
                    ));
                }
                _ => {}
            }
        }
        if let Value::Class(name) = &function
            && bela_core::Func::from_name(name).is_some()
        {
            return c.call_value(&function, args);
        }
        return base::construct(c, &function, args, kwargs);
    }
    c.host.call_kw_preserving(&function, args, kwargs)
}
pub fn call(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    invoke(c, global(c, name)?, args, vec![])
}
pub fn has(c: &Ctx<'_>, types: &Value, name: &str) -> Result<bool> {
    if !c.host.exports_containers()
        && matches!(
            types,
            Value::None | Value::Int(_) | Value::Bool(_) | Value::Float(_)
        )
    {
        return Err(bela_core::Error::Type(format!(
            "argument of type '{}' is not a container or iterable",
            c.host.type_name(types)
        ))
        .into());
    }
    slot::contains(c, types, &Value::str(name))
}

pub fn convolved(c: &Ctx<'_>, v: &Value, x: &Value, maxsqrtn: &Value) -> Result<Option<Value>> {
    let n = slot::len(c, v)?;
    let mut initial = vec![Value::int(1)];
    initial.extend((1..n).map(|_| Value::int(0)));
    let mut t = sequence(initial);
    let one = Value::int(1);
    let count = if c.truthy(&c.host.rich_compare(">", maxsqrtn, &one)?)? {
        maxsqrtn
    } else {
        &one
    };
    let count = c.host.index_integer(count)?.to_big();
    let mut d = BigInt::zero();
    while d < count {
        let mut next = Vec::new();
        for n in 0..slot::len(c, v)? {
            let mut sum = Value::int(0);
            for i in 0..=n {
                let product = binary(c, Arith::Mul, item(c, &t, n - i)?, item(c, v, i)?)?;
                sum = binary(c, Arith::Add, sum, product)?;
            }
            next.push(sum);
        }
        t = sequence(next);
        let function = global(c, "guess_generating_function_rational")?;
        let g = invoke(c, function, vec![t.clone()], vec![("X".into(), x.clone())])?;
        if c.truthy(&g)? {
            let exponent = call(
                c,
                "Rational",
                vec![Value::int(1), Value::Int((&d + BigInt::one()).into())],
            )?;
            return Ok(Some(power(c, g, exponent)?));
        }
        d += 1;
    }
    Ok(None)
}

pub fn by_factorial(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let iterator = iter::of(c, v)?;
    let mut f = Value::Expr(c.core.one());
    let mut w = Vec::new();
    let mut i = 0usize;
    while let Some(k) = c.host.next_object(&iterator)? {
        f = binary(c, Arith::Mul, f, Value::int_u64(i.max(1) as u64))?;
        w.push(c.host.div(c.core, &k, &f)?);
        i += 1;
    }
    Ok(sequence(w))
}

pub fn logarithmic(c: &Ctx<'_>, v: &Value, alternating: bool) -> Result<Value> {
    let iterator = iter::of(c, v)?;
    let mut w = Vec::new();
    let mut f = Value::Expr(c.core.integer(-1));
    let mut i = 0usize;
    while let Some(k) = c.host.next_object(&iterator)? {
        let k = if alternating {
            f = raw_ops::negate(c, &f)?;
            binary(c, Arith::Mul, f.clone(), k)?
        } else {
            k
        };
        let denominator = call(c, "Integer", vec![Value::int_u64((i + 1) as u64)])?;
        w.push(c.host.div(c.core, &k, &denominator)?);
        i += 1;
    }
    Ok(sequence(w))
}

pub fn log_derivative(c: &Ctx<'_>, v: &Value, a: Value) -> Result<Value> {
    let w = list::new(Vec::new());
    for n in 0..slot::len(c, v)?.saturating_sub(1) {
        let first = binary(
            c,
            Arith::Mul,
            item(c, v, n + 1)?,
            Value::int_u64((n + 1) as u64),
        )?;
        let mut sum = Value::int(0);
        for i in 0..n {
            let term = list::get_item(&w, -(i as i64) - 1)?;
            let product = binary(c, Arith::Mul, term, item(c, v, i + 1)?)?;
            sum = binary(c, Arith::Add, sum, product)?;
        }
        let numerator = binary(c, Arith::Sub, first, sum)?;
        list::append(&w, c.host.div(c.core, &numerator, &a)?)?;
    }
    Ok(Value::Shared(w.object()))
}

pub fn integral_exp(c: &Ctx<'_>, g: Value, x: &Value) -> Result<Value> {
    let exp = global(c, "exp")?;
    let integrated = call(c, "integrate", vec![g, x.clone()])?;
    invoke(c, exp, vec![integrated], vec![])
}
pub fn contains_result(result: &[(Value, Value)], key: &str) -> bool {
    result
        .iter()
        .any(|(k, _)| matches!(k, Value::Str(s) if s.as_ref() == key))
}
pub fn store(result: &mut Vec<(Value, Value)>, key: &str, value: Value) {
    result.push((Value::str(key), value));
}

pub fn guess_generating_function(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    let x_default = if !c.host.exports_containers() && a.given(1).is_none() {
        Value::Builtin("_default_x")
    } else {
        a.value(1)
    };
    let x = match x_default {
        Value::Builtin("_default_x") => Value::Expr(c.core.symbol("x")),
        x => x,
    };
    let types_default = if !c.host.exports_containers() && a.given(2).is_none() {
        Value::Builtin("_default_types")
    } else {
        a.value(2)
    };
    let mut types = match types_default {
        Value::Builtin("_default_types") => Value::Tuple(vec![Value::str("all")]),
        types => types,
    };
    if has(c, &types, "all")? {
        types = Value::Tuple(
            ["ogf", "egf", "lgf", "hlgf", "lgdogf", "lgdegf"]
                .map(Value::str)
                .to_vec(),
        );
    }
    let maxsqrtn = a.value(3);
    let mut result = Vec::new();
    if has(c, &types, "ogf")?
        && let Some(g) = convolved(c, &v, &x, &maxsqrtn)?
    {
        store(&mut result, "ogf", g);
    }
    if has(c, &types, "egf")? {
        let w = by_factorial(c, &v)?;
        if let Some(g) = convolved(c, &w, &x, &maxsqrtn)? {
            store(&mut result, "egf", g);
        }
    }
    if has(c, &types, "lgf")? {
        let w = logarithmic(c, &v, true)?;
        if let Some(g) = convolved(c, &w, &x, &maxsqrtn)? {
            store(&mut result, "lgf", g);
        }
    }
    if has(c, &types, "hlgf")? {
        let w = logarithmic(c, &v, false)?;
        if let Some(g) = convolved(c, &w, &x, &maxsqrtn)? {
            store(&mut result, "hlgf", g);
        }
    }
    if c.truthy(
        &c.host
            .rich_compare("!=", &item(c, &v, 0)?, &Value::int(0))?,
    )? && (has(c, &types, "lgdogf")?
        || (has(c, &types, "ogf")? && !contains_result(&result, "ogf")))
    {
        let sympify = global(c, "sympify")?;
        let first = item(c, &v, 0)?;
        let constant = invoke(c, sympify, vec![first], vec![])?;
        let w = log_derivative(c, &v, constant)?;
        if let Some(g) = convolved(c, &w, &x, &maxsqrtn)? {
            store(&mut result, "lgdogf", g.clone());
            if !contains_result(&result, "ogf") {
                store(&mut result, "ogf", integral_exp(c, g, &x)?);
            }
        }
    }
    if c.truthy(
        &c.host
            .rich_compare("!=", &item(c, &v, 0)?, &Value::int(0))?,
    )? && (has(c, &types, "lgdegf")?
        || (has(c, &types, "egf")? && !contains_result(&result, "egf")))
    {
        let z = by_factorial(c, &v)?;
        let constant = item(c, &z, 0)?;
        let w = log_derivative(c, &z, constant)?;
        if let Some(g) = convolved(c, &w, &x, &maxsqrtn)? {
            store(&mut result, "lgdegf", g.clone());
            if !contains_result(&result, "egf") {
                store(&mut result, "egf", integral_exp(c, g, &x)?);
            }
        }
    }
    Ok(Value::Dict(result))
}

crate::register_ops! { GUESS_GENERATING_FUNCTION, }

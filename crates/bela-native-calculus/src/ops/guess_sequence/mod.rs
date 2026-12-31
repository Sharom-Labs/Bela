//! Successive-ratio interpolation using live sequence and arithmetic protocols.

use crate::object::{attr, base, callable, dict, generator, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Host, Result, Value, raw_ops};
use bela_core::{Compound, Error, Integer, Node, Number};

pub const HOME: &str = "sympy.concrete.guess";

pub static GUESS: Op = Op::function(
    "guess",
    "sympy.concrete.guess.guess",
    &[
        pos("l", Ty::Any),
        opt("all", Ty::Any, Lit::Bool(false)),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
        opt("niter", Ty::Any, Lit::Int(2)),
        opt("variables", Ty::Any, Lit::None),
    ],
    Ty::Any,
    guess,
)
.borrow_objects();

pub fn sequence(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
pub fn item(c: &Ctx<'_>, value: &Value, index: Value) -> Result<Value> {
    if matches!(
        value,
        Value::List(_) | Value::Tuple(_) | Value::Str(_) | Value::Bytes(_)
    ) {
        return crate::indexed::item(c, value, &index);
    }
    slot::get_item(c, value, &index)
}
pub fn prefix(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    item(
        c,
        value,
        Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::int(-1),
            step: Value::None,
            original: None,
        })),
    )
}
pub fn at(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    item(c, value, Value::int_u64(index as u64))
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, op, &a, &b)
}
pub fn compare(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare(op, a, b)?)
}
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let fallback = match name {
        "Rational" | "Product" => Value::Class(name.into()),
        "rinterp" => Value::Builtin("rational_interpolate"),
        _ => Value::Builtin(name),
    };
    base::global_value(c, HOME, name, fallback)
}
pub fn invoke(
    c: &Ctx<'_>,
    function: Value,
    mut args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if !c.host.exports_containers() {
        if matches!(function, Value::Builtin("rational_interpolate")) {
            let mut points = Vec::new();
            while let Some(point) = c.host.next_object(&args[0])? {
                points.push(point);
            }
            args[0] = Value::List(points);
        }
        if let Value::Class(name) = &function {
            if name.as_ref() == "Product" {
                return super::concrete::construct(
                    c,
                    Compound::Product,
                    args[0].clone(),
                    &args[1..],
                    kwargs,
                );
            }
            if name.as_ref() == "Rational" {
                let rational = |value: &Value| -> Result<num_rational::BigRational> {
                    let expression = c.sympify_expr(value)?;
                    if let Node::Number(number) = expression.node() {
                        return Ok(match number {
                            Number::Float(number) => number
                                .to_big_rational()
                                .ok_or_else(bela_core::number::too_large)?,
                            _ => number.to_big_rational().expect("exact number"),
                        });
                    }
                    Err(Error::Type(format!("invalid input: {}", c.host.to_str(value)?)).into())
                };
                let (p, q) = (rational(&args[0])?, rational(&args[1])?);
                return Ok(Value::Expr(c.core.rational(
                    Integer::from_big(p.numer() * q.denom()),
                    Integer::from_big(p.denom() * q.numer()),
                )?));
            }
        }
        if matches!(function, Value::Builtin("enumerate")) {
            let iterator = iter::of(c, &args[0])?;
            let mut index = 1u64;
            return Ok(generator::builtin(
                "enumerate",
                Box::new(move || {
                    let Some(value) = crate::NativeHost.next_object(&iterator)? else {
                        return Ok(None);
                    };
                    let result = Value::Tuple(vec![Value::int_u64(index), value]);
                    index += 1;
                    Ok(Some(result))
                }),
            ));
        }
        if let Some(value) = callable::call(c, &function, &args, &kwargs) {
            return value;
        }
        return base::construct(c, &function, args, kwargs);
    }
    c.host.call_kw_preserving(&function, args, kwargs)
}
pub fn substitution(c: &Ctx<'_>, value: &Value, symbol: &Value, n: usize) -> Result<Value> {
    let function = attr::get(c, value, "subs")?;
    let mapping = dict::new(dict::Flavor::Dict);
    dict::set_item(c, &mapping, symbol.clone(), Value::int_u64(n as u64))?;
    base::construct(c, &function, vec![Value::Shared(mapping.object())], vec![])
}
pub fn guess(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut terms = a.value(0);
    let iterator = iter::of(c, &prefix(c, &terms)?)?;
    while let Some(value) = c.host.next_object(&iterator)? {
        if compare(c, "==", &value, &Value::int(0))? {
            return Ok(sequence(vec![]));
        }
    }
    let total = slot::len(c, &terms)?;
    let bound = Value::Int((num_bigint::BigInt::from(total) - num_bigint::BigInt::from(1)).into());
    let count = if compare(c, "<", &a.value(3), &bound)? {
        a.value(3)
    } else {
        bound
    };
    let product = global(
        c,
        if c.truthy(&a.value(2))? {
            "product"
        } else {
            "Product"
        },
    )?;
    let symbols = if a.value(4).is_none() {
        let function = global(c, "symbols")?;
        invoke(
            c,
            function,
            vec![Value::str(&format!("i:{}", c.host.to_str(&count)?))],
            vec![],
        )?
    } else {
        a.value(4)
    };
    let iterator = iter::of(c, &symbols)?;
    let mut history = Vec::new();
    let mut result = Vec::new();
    let mut k = 0usize;
    while let Some(symbol) = c.host.next_object(&iterator)? {
        history.push(terms.clone());
        let n = slot::len(c, &terms)?;
        let candidates = sequence(vec![]);
        for degree in (0..n.saturating_sub(2)).rev() {
            let interpolate = global(c, "rinterp")?;
            let enumerate = global(c, "enumerate")?;
            let data = prefix(c, &history[k])?;
            let data = invoke(
                c,
                enumerate,
                vec![data],
                vec![("start".into(), Value::int(1))],
            )?;
            let candidate = invoke(
                c,
                interpolate,
                vec![data, Value::int_u64(degree as u64)],
                vec![("X".into(), symbol.clone())],
            )?;
            let denominator = invoke(c, global(c, "denom")?, vec![candidate.clone()], vec![])?;
            if compare(
                c,
                "!=",
                &substitution(c, &denominator, &symbol, n)?,
                &Value::int(0),
            )? && compare(
                c,
                "==",
                &binary(
                    c,
                    Arith::Sub,
                    substitution(c, &candidate, &symbol, n)?,
                    item(c, &history[k], Value::int(-1))?,
                )?,
                &Value::int(0),
            )? && !slot::contains(c, &candidates, &candidate)?
            {
                attr::call(c, &candidates, "append", vec![candidate])?;
            }
        }
        if c.truthy(&candidates)? {
            let mut candidates = candidates;
            for i in (0..k).rev() {
                let mut next = Vec::new();
                let iterator = iter::of(c, &candidates)?;
                while let Some(value) = c.host.next_object(&iterator)? {
                    let initial = at(c, &history[i], 0)?;
                    let limits = Value::Tuple(vec![
                        at(c, &symbols, i + 1)?,
                        Value::int(1),
                        binary(c, Arith::Sub, at(c, &symbols, i)?, Value::int(1))?,
                    ]);
                    let value = invoke(c, product.clone(), vec![value, limits], vec![])?;
                    next.push(binary(c, Arith::Mul, initial, value)?);
                }
                candidates = sequence(next);
            }
            if !c.truthy(&a.value(1))? {
                return Ok(candidates);
            }
            result.extend(iter::items(c, &candidates)?);
        }
        let mut ratios = Vec::new();
        for i in 0..total.saturating_sub(k + 1) {
            let constructor = global(c, "Rational")?;
            let numerator = at(c, &terms, i + 1)?;
            let denominator = at(c, &terms, i)?;
            ratios.push(invoke(
                c,
                constructor,
                vec![numerator, denominator],
                vec![],
            )?);
        }
        terms = sequence(ratios);
        k += 1;
    }
    Ok(sequence(result))
}

crate::register_ops! { GUESS, }

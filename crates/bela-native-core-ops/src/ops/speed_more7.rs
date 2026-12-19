//! Small numeric and tuple operations, including their raw-object protocols.
use super::polys::elements::operators::{self, Arith};
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_core::{Error, Integer, Node, Special};

fn scalar(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    Ok(c.host
        .exact_integer(v)?
        .map_or_else(|| v.clone(), Value::Int))
}
fn binary(c: &Ctx<'_>, op: Arith, x: &Value, y: &Value) -> Result<Value> {
    operators::binary(c, op, &scalar(c, x)?, &scalar(c, y)?)
}
fn maximum(c: &Ctx<'_>, x: Value, y: Value) -> Result<Value> {
    Ok(if c.truthy(&c.host.rich_compare(">", &y, &x)?)? {
        y
    } else {
        x
    })
}
fn neg(c: &Ctx<'_>, x: Value) -> Result<Value> {
    Ok(match scalar(c, &x)? {
        Value::Int(n) => Value::Int(Integer::from_big(-n.to_big())),
        Value::Float(n) => Value::Float(-n),
        Value::Expr(e) => Value::Expr(c.core.neg(&e)?),
        other => return c.host.call_method(&other, "__neg__", vec![], vec![]),
    })
}
fn fastlog(c: &Ctx<'_>, x: &Value) -> Result<Value> {
    if !c.truthy(x)? || c.host.eq(x, &Value::Tuple(vec![Value::int(0); 4]))? {
        return Ok(Value::Float(f64::NEG_INFINITY));
    }
    let e = c.host.sequence_item(x, 2)?;
    let width = c.host.sequence_item(x, 3)?;
    binary(c, Arith::Add, &e, &width)
}
fn unpack_quad(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if let Some(fields) = c.host.exact_tuple_items(value)? {
        return match fields.len() {
            4 => Ok(fields),
            n if n < 4 => Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 4, got {n})"
            ))
            .into()),
            _ => {
                Err(Error::InvalidArgument("too many values to unpack (expected 4)".into()).into())
            }
        };
    }
    let iterator = c.host.iterator(value)?;
    let mut fields = Vec::with_capacity(4);
    for _ in 0..4 {
        let Some(value) = c.host.next_object(&iterator)? else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 4, got {})",
                fields.len()
            ))
            .into());
        };
        fields.push(value);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 4)".into()).into());
    }
    Ok(fields)
}
fn integer_size(c: &Ctx<'_>, value: &Value) -> Result<Option<Option<BigInt>>> {
    let Some(fields) = c.host.exact_integer_tuple(value)? else {
        return Ok(None);
    };
    if fields.len() != 4 {
        return Ok(None);
    }
    Ok(Some(if fields.iter().all(Integer::is_zero) {
        None
    } else {
        Some(fields[2].to_big() + fields[3].to_big())
    }))
}
fn accuracy(c: &Ctx<'_>, result: &Value) -> Result<Value> {
    if matches!(result, Value::Expr(e) if matches!(e.node(), Node::Special(Special::ComplexInfinity)))
        || c.host.same_object(result, &Value::Builtin("zoo"))
    {
        return Ok(Value::Float(f64::INFINITY));
    }
    let parts = unpack_quad(c, result)?;
    if !c.truthy(&parts[1])? {
        return Ok(if !c.truthy(&parts[0])? {
            Value::Float(f64::INFINITY)
        } else {
            parts[2].clone()
        });
    }
    if !c.truthy(&parts[0])? {
        return Ok(parts[3].clone());
    }
    if let (Some(ra), Some(ia), Some(re), Some(im)) = (
        c.host.exact_integer(&parts[2])?,
        c.host.exact_integer(&parts[3])?,
        integer_size(c, &parts[0])?,
        integer_size(c, &parts[1])?,
    ) {
        return Ok(match (re, im) {
            (Some(re), Some(im)) => {
                let error = (&re - ra.to_big()).max(&im - ia.to_big());
                Value::Int(Integer::from_big(re.max(im) - error))
            }
            (Some(_), None) => Value::Int(ra),
            (None, Some(_)) => Value::Int(ia),
            (None, None) => Value::Float(f64::NAN),
        });
    }
    let re = fastlog(c, &parts[0])?;
    let im = fastlog(c, &parts[1])?;
    let error = maximum(
        c,
        binary(c, Arith::Sub, &re, &parts[2])?,
        binary(c, Arith::Sub, &im, &parts[3])?,
    )?;
    let relative = binary(c, Arith::Sub, &error, &maximum(c, re, im)?)?;
    neg(c, relative)
}
macro_rules! function {
    ($id:ident, $name:literal, $home:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::function($name, $home, $params, Ty::Any, $kernel).borrow_objects();
    };
}
function!(
    BITCOUNT,
    "bitcount",
    "sympy.core.evalf.bitcount",
    &[pos("n", Ty::Any)],
    |c, a| {
        Ok(Value::Int(Integer::from(BigInt::from(
            c.host.int(&a.value(0))?.to_big().bits(),
        ))))
    }
);
function!(
    FASTLOG,
    "fastlog",
    "sympy.core.evalf.fastlog",
    &[pos("x", Ty::Any)],
    |c, a| fastlog(c, &a.value(0))
);
function!(
    ACCURACY,
    "complex_accuracy",
    "sympy.core.evalf.complex_accuracy",
    &[pos("result", Ty::Any)],
    |c, a| accuracy(c, &a.value(0))
);
function!(
    CHECK_TARGET,
    "check_target",
    "sympy.core.evalf.check_target",
    &[
        pos("expr", Ty::Any),
        pos("result", Ty::Any),
        pos("prec", Ty::Any)
    ],
    |c, a| {
        let accuracy = accuracy(c, &a.value(1))?;
        if c.truthy(&c.host.rich_compare("<", &accuracy, &a.value(2))?)? {
            return Err(Error::PrecisionExhausted(format!("Failed to distinguish the expression: \n\n{}\n\nfrom zero. Try simplifying the input, using chop=True, or providing a higher maxn for evalf", c.host.to_str(&a.value(0))?)).into());
        }
        Ok(Value::None)
    }
);

fn bound(c: &Ctx<'_>, value: &Value, n: usize) -> Result<usize> {
    let value = c.host.sequence_bound(value)?.to_big();
    let value = if value < BigInt::from(0) {
        value + n
    } else {
        value
    };
    Ok(if value < BigInt::from(0) {
        0
    } else {
        value.to_usize().unwrap_or(usize::MAX).min(n)
    })
}
fn tuple_search(c: &Ctx<'_>, a: &Args, index: bool) -> Result<Value> {
    let args = c.host.borrow_attr(&a.value(0), "args")?;
    let name = if index { "index" } else { "count" };
    let start_none =
        !index || a.value(2).is_none() || c.host.same_object(&a.value(2), &Value::None);
    let stop_none = !index || a.value(3).is_none() || c.host.same_object(&a.value(3), &Value::None);
    if let Some(method) = c.host.sequence_method_override(&args, name)? {
        let mut values = vec![a.value(1)];
        if index {
            if !stop_none {
                values.extend([a.value(2), a.value(3)]);
            } else if !start_none {
                values.push(a.value(2));
            }
        }
        return c.host.call_object(&method, values);
    }
    // Builtin tuple search reads raw fields, bypassing a tuple subclass's
    // __len__, __iter__ and __getitem__ overrides just as CPython does.
    let items = c.host.tuple_items(&args)?;
    let n = items.len();
    let (start, stop) = if index {
        let start = if start_none && stop_none {
            0
        } else {
            bound(c, &a.value(2), n)?
        };
        let stop = if stop_none {
            n
        } else {
            bound(c, &a.value(3), n)?
        };
        (start, stop)
    } else {
        (0, n)
    };
    let mut count = 0_i64;
    for i in start..stop {
        let value = items[i].clone();
        if c.host.same_object(&value, &a.value(1)) || c.host.eq(&value, &a.value(1))? {
            if index {
                return Ok(Value::Int(Integer::from(BigInt::from(i))));
            }
            count += 1;
        }
    }
    if index {
        return Err(Error::InvalidArgument("tuple.index(x): x not in tuple".into()).into());
    }
    Ok(Value::int(count))
}
pub static TUPLE_COUNT: Op = Op::method(
    "Tuple.tuple_count",
    "sympy.core.containers.Tuple.tuple_count",
    "Tuple",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    |c, a| tuple_search(c, a, false),
)
.borrow_objects();
pub static TUPLE_INDEX: Op = Op::method(
    "Tuple.index",
    "sympy.core.containers.Tuple.index",
    "Tuple",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        opt("start", Ty::Any, Lit::None),
        opt("stop", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| tuple_search(c, a, true),
)
.borrow_objects();

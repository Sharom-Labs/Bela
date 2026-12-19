//! Raw complex finalization preserves the caller's tuples and unbounded accuracy.
use super::polys::elements::operators::{Arith, binary};
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Op, Ty, pos},
};
use bela_core::{Error, Integer, bela_mp::exponent::Exponent};
fn size(c: &Ctx<'_>, v: &Value) -> Result<Exponent> {
    let xs = crate::context::readers::list(c, v)?;
    if xs.len() < 4 {
        return Err(Error::Index("tuple index out of range".into()).into());
    }
    Ok(Exponent::from(c.host.int(&xs[2])?.to_big()) + Exponent::from(c.host.int(&xs[3])?.to_big()))
}
fn finalize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let re = a.value(0);
    let im = a.value(1);
    let prec = a.value(2);
    let zero = Value::Tuple(vec![Value::int(0); 4]);
    let rz = c.host.eq(&re, &zero)?;
    let iz = c.host.eq(&im, &zero)?;
    if rz && iz {
        return Err(Error::InvalidArgument("got complex zero with unknown accuracy".into()).into());
    }
    if rz {
        return Ok(Value::Tuple(vec![Value::None, im, Value::None, prec]));
    }
    if iz {
        return Ok(Value::Tuple(vec![re, Value::None, prec, Value::None]));
    }
    let (real_dominant, loss) = bela_core::relative_accuracy_loss(&size(c, &re)?, &size(c, &im)?);
    let smaller = binary(
        c,
        Arith::Add,
        &prec,
        &Value::Int(Integer::from_big(loss.to_big())),
    )?;
    let (real_accuracy, imag_accuracy) = if real_dominant {
        (prec, smaller)
    } else {
        (smaller, prec)
    };
    Ok(Value::Tuple(vec![re, im, real_accuracy, imag_accuracy]))
}
pub static FINALIZE: Op = Op::function(
    "finalize_complex",
    "sympy.core.evalf.finalize_complex",
    &[pos("re", Ty::Any), pos("im", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    finalize,
)
.borrow_objects();

fn exponent(v: &Value) -> Option<Exponent> {
    match v {
        Value::Int(n) => Some(Exponent::from(n.to_big())),
        _ => None,
    }
}
fn raw_int(n: Exponent) -> Value {
    Value::Int(Integer::from_big(n.to_big()))
}
fn chop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let prec = a.value(1);
    if matches!(c.host.basic_expr(&value)?,Some(e) if matches!(e.node(),bela_core::Node::Special(bela_core::Special::ComplexInfinity)))
    {
        return Ok(value);
    }
    let iterator = c.host.iterator(&value)?;
    let mut parts = vec![];
    for _ in 0..5 {
        let item = if matches!(iterator, Value::Foreign(_)) {
            match c
                .host
                .call_method_preserving(&iterator, "__next__", vec![], vec![])
            {
                Ok(v) => Some(v),
                Err(error) => {
                    let stopped = match &error {
                        crate::NativeError::Core(Error::StopIteration) => true,
                        crate::NativeError::Core(core @ Error::Foreign(_)) => {
                            let exception =
                                c.host.error_value(crate::NativeError::Core(core.clone()))?;
                            let cls = c.host.get_attr(&exception, "__class__")?;
                            let mro = c.host.get_attr(&cls, "__mro__")?;
                            let mut found = false;
                            for base in c.host.tuple_items(&mro)? {
                                if c.host
                                    .str_arg(&c.host.get_attr(&base, "__module__")?)
                                    .as_deref()
                                    == Some("builtins")
                                    && c.host
                                        .str_arg(&c.host.get_attr(&base, "__name__")?)
                                        .as_deref()
                                        == Some("StopIteration")
                                {
                                    found = true;
                                    break;
                                }
                            }
                            found
                        }
                        _ => false,
                    };
                    if stopped { None } else { return Err(error) }
                }
            }
        } else {
            c.host.next_item(&iterator)?
        };
        match item {
            Some(v) => parts.push(v),
            None => break,
        }
    }
    if parts.len() != 4 {
        return Err(Error::InvalidArgument(if parts.len() < 4 {
            format!(
                "not enough values to unpack (expected 4, got {})",
                parts.len()
            )
        } else {
            "too many values to unpack (expected 4)".into()
        })
        .into());
    }
    let specials = [(0, -456, -2), (1, -789, -3), (0, -123, -1)];
    let threshold = || binary(c, Arith::Sub, &Value::int(4), &prec);
    for k in 0..2 {
        if !c.truthy(&parts[k])? {
            continue;
        }
        let mut special = false;
        for (s, e, b) in specials {
            if c.host.eq(
                &parts[k],
                &Value::Tuple(vec![
                    Value::int(s),
                    Value::int(0),
                    Value::int(e),
                    Value::int(b),
                ]),
            )? {
                special = true;
                break;
            }
        }
        if special {
            continue;
        }
        let iszero = c
            .host
            .eq(&parts[k], &Value::Tuple(vec![Value::int(0); 4]))?;
        let s = size(c, &parts[k])?;
        let drop = if iszero {
            c.host
                .compare("<", &Value::Float(f64::NEG_INFINITY), &threshold()?)?
        } else if let Some(p) = exponent(&prec) {
            bela_core::chop_absolute_size(&s, &p)
        } else {
            c.host.compare("<", &raw_int(s), &threshold()?)?
        };
        if drop {
            parts[k] = Value::None;
            parts[k + 2] = Value::None
        }
    }
    if c.truthy(&parts[0])? && c.truthy(&parts[1])? {
        let delta = size(c, &parts[0])? - size(c, &parts[1])?;
        for k in 0..2 {
            if !c.host.compare("<", &parts[k + 2], &Value::int(2))? {
                continue;
            }
            let drop = if let (Some(p), Some(acc)) = (exponent(&prec), exponent(&parts[k + 2])) {
                bela_core::chop_relative_size(&delta, &acc, &p, k == 1)
            } else {
                let difference = binary(c, Arith::Sub, &raw_int(delta.clone()), &parts[k + 2])?;
                if k == 0 {
                    c.host.compare("<=", &difference, &threshold()?)?
                } else {
                    c.host.compare(
                        ">=",
                        &difference,
                        &binary(c, Arith::Sub, &prec, &Value::int(4))?,
                    )?
                }
            };
            if drop {
                parts[k] = Value::None;
                parts[k + 2] = Value::None
            }
        }
    }
    Ok(Value::Tuple(parts))
}
pub static CHOP: Op = Op::function(
    "chop_parts",
    "sympy.core.evalf.chop_parts",
    &[pos("value", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    chop,
)
.borrow_objects();

//! Source sparse power and its private algorithms; class-scaffolded.
use super::sparse_add22::{items, owner};
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
const MODULE: &str = "sympy.polys.rings";
static MULTINOMIAL_COEFFICIENTS: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("multinomial_coefficients");
pub static POLYELEMENT_DUNDER_POW: Op = Op::method(
    "PolyElement.__pow__",
    "sympy.polys.rings.PolyElement.__pow__",
    "PolyElement",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    power,
)
.borrow_objects();
pub static POW_GENERIC: Op = Op::method(
    "PolyElement._pow_generic",
    "sympy.polys.rings.PolyElement._pow_generic",
    "PolyElement",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    generic,
)
.borrow_objects();
pub static POW_MULTINOMIAL: Op = Op::method(
    "PolyElement._pow_multinomial",
    "sympy.polys.rings.PolyElement._pow_multinomial",
    "PolyElement",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    multinomial,
)
.borrow_objects();
crate::register_ops! { POLYELEMENT_DUNDER_POW, POW_GENERIC, POW_MULTINOMIAL }
/// PRIVATE_FUNCTIONS: retain the exponent's actual runtime numeric protocol;
/// canonical native scalars use the existing primitive nonnegative power.
fn coefficient_power(c: &Ctx<'_>, value: &Value, n: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("**", value, n)? {
        return Ok(value);
    }
    let exponent = usize::try_from(c.index(n, "n")?)
        .map_err(|_| Error::InvalidArgument("negative exponent".into()))?;
    crate::raw_ops::natural_power(c, value, exponent)
}
fn power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = owner(c, a.value(0))?;
    let mut n = a.value(1);
    let check = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let int = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
    let is_integer = if matches!(check, Value::Builtin("isinstance")) {
        c.host.instance_of(
            &n,
            &if matches!(int, Value::Builtin("int")) {
                Value::Class("int".into())
            } else {
                int.clone()
            },
        )?
    } else {
        c.truthy(&base::construct(c, &check, vec![n.clone(), int], vec![])?)?
    };
    if !is_integer {
        return Err(Error::Type(format!(
            "exponent must be an integer, got {}",
            c.host.to_str(&n)?
        ))
        .into());
    }
    if c.truthy(&c.host.rich_compare("<", &n, &Value::int(0))?)? {
        return Err(Error::InvalidArgument(format!(
            "exponent must be a non-negative integer, got {}",
            c.host.to_str(&n)?
        ))
        .into());
    }
    let ring = attr::get(c, &this, "ring")?;
    if !c.truthy(&n)? {
        if c.truthy(&this)? {
            return attr::get(c, &ring, "one");
        }
        return Err(Error::InvalidArgument("0**0".into()).into());
    }
    if compare::equal(c, &length(c, &this)?, &Value::int(1))? {
        let list = base::global_value(c, MODULE, "list", Value::Builtin("list"))?;
        let terms = attr::call(c, &this, "items", vec![])?;
        let terms = super::sparse_add22::source_list(c, list, terms)?;
        let pair = slot::get_item(c, &terms, &Value::int(0))?;
        let [monomial, coefficient] = super::ddm_object10::unpack_shape(c, &pair)?;
        let output = owner(c, attr::get(c, &ring, "zero")?)?;
        let one = attr::get(c, &attr::get(c, &ring, "domain")?, "one")?;
        let same = compare::equal(c, &coefficient, &one)?;
        let key = attr::call(c, &ring, "monomial_pow", vec![monomial, n.clone()])?;
        let value = if same {
            coefficient
        } else {
            coefficient_power(c, &coefficient, &n)?
        };
        slot::set_item(c, &output, key, value)?;
        return Ok(output);
    }
    let int = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
    n = if matches!(int, Value::Builtin("int")) {
        Value::Int(c.host.int(&n)?)
    } else {
        base::construct(c, &int, vec![n], vec![])?
    };
    if c.truthy(&c.host.rich_compare("<", &n, &Value::int(0))?)? {
        return Err(Error::InvalidArgument("Negative exponent".into()).into());
    }
    if compare::equal(c, &n, &Value::int(1))? {
        return attr::call(c, &this, "copy", vec![]);
    }
    if compare::equal(c, &n, &Value::int(2))? {
        return attr::call(c, &this, "square", vec![]);
    }
    if compare::equal(c, &n, &Value::int(3))? {
        let square = attr::call(c, &this, "square", vec![])?;
        return crate::raw_ops::binary(c, Arith::Mul, &this, &square);
    }
    let method = if c.truthy(
        &c.host
            .rich_compare("<=", &length(c, &this)?, &Value::int(5))?,
    )? {
        "_pow_multinomial"
    } else {
        "_pow_generic"
    };
    attr::call(c, &this, method, vec![n])
}
/// PRIVATE_FUNCTIONS: the source binary-power loop after its int conversion.
fn generic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut value = owner(c, a.value(0))?;
    let mut output = attr::get(c, &attr::get(c, &value, "ring")?, "one")?;
    let mut n = a.value(1);
    loop {
        let bit = if let Some(bit) = c.host.binary_operator("&", &n, &Value::int(1))? {
            bit
        } else {
            match &n {
                Value::Int(integer) => {
                    Value::Int((integer.to_big() & num_bigint::BigInt::from(1)).into())
                }
                Value::Bool(value) => Value::int(i64::from(*value)),
                _ => {
                    return Err(Error::Type(
                        "unsupported operand type(s) for &: exponent and int".into(),
                    )
                    .into());
                }
            }
        };
        if c.truthy(&bit)? {
            output = crate::raw_ops::binary(c, Arith::Mul, &output, &value)?;
            n = if let Some(value) = c.host.inplace_operator("-", &n, &Value::int(1))? {
                value
            } else {
                crate::raw_ops::binary(c, Arith::Sub, &n, &Value::int(1))?
            };
            if !c.truthy(&n)? {
                break;
            }
        }
        value = attr::call(c, &value, "square", vec![])?;
        n = crate::raw_ops::floor_divide(c, &n, &Value::int(2))?;
    }
    Ok(output)
}
/// PRIVATE_FUNCTIONS: source multinomial accumulation retains coefficient
/// power/multiply/add callbacks and the prescribed enumeration order.
fn multinomial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = owner(c, a.value(0))?;
    let function = base::global_value(
        c,
        MODULE,
        "multinomial_coefficients",
        Value::Builtin("multinomial_coefficients"),
    )?;
    let arguments = vec![length(c, &this)?, a.value(1)];
    let coefficients = if matches!(function, Value::Builtin("multinomial_coefficients")) {
        c.host
            .call_operation(c, &MULTINOMIAL_COEFFICIENTS, arguments)?
    } else {
        base::construct(c, &function, arguments, vec![])?
    };
    let multinomials = items(c, &coefficients)?;
    let ring = attr::get(c, &this, "ring")?;
    let mulpow = attr::get(c, &ring, "monomial_mulpow")?;
    let zero_monomial = attr::get(c, &ring, "zero_monom")?;
    let terms = attr::call(c, &this, "items", vec![])?;
    let zero = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
    let output = owner(c, attr::get(c, &ring, "zero")?)?;
    while let Some(pair) = c.host.next_object(&multinomials)? {
        let [exponents, mut coefficient] = super::ddm_object10::unpack_shape(c, &pair)?;
        let mut monomial = zero_monomial.clone();
        let (pairs, second) = source_zip(c, exponents, terms.clone())?;
        while let Some(pair) = c.host.next_object(&pairs)? {
            let pair = if let Some(second) = &second {
                let Some(term) = c.host.next_object(second)? else {
                    break;
                };
                Value::Tuple(vec![pair, term])
            } else {
                pair
            };
            let [exponent, term] = super::ddm_object10::unpack_shape(c, &pair)?;
            let [key, value] = super::ddm_object10::unpack_shape(c, &term)?;
            if c.truthy(&exponent)? {
                monomial =
                    base::construct(c, &mulpow, vec![monomial, key, exponent.clone()], vec![])?;
                let value = coefficient_power(c, &value, &exponent)?;
                coefficient =
                    if let Some(value) = c.host.inplace_operator("*", &coefficient, &value)? {
                        value
                    } else {
                        crate::raw_ops::binary(c, Arith::Mul, &coefficient, &value)?
                    };
            }
        }
        let tuple = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
        let monomial = if matches!(tuple, Value::Builtin("tuple")) {
            Value::Tuple(iter::items(c, &monomial)?)
        } else {
            base::construct(c, &tuple, vec![monomial], vec![])?
        };
        let old = attr::call(c, &output, "get", vec![monomial.clone(), zero.clone()])?;
        let coefficient = crate::raw_ops::binary(c, Arith::Add, &old, &coefficient)?;
        if c.truthy(&coefficient)? {
            slot::set_item(c, &output, monomial, coefficient)?;
        } else if slot::contains(c, &output, &monomial)? {
            slot::del_item(c, &output, &monomial)?;
        }
    }
    Ok(output)
}

/// PRIVATE_FUNCTIONS: live source len binding, never an owner-shape probe.
fn length(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let len = base::global_value(c, MODULE, "len", Value::Builtin("len"))?;
    if matches!(len, Value::Builtin("len")) {
        Ok(Value::int_u64(slot::len(c, value)? as u64))
    } else {
        base::construct(c, &len, vec![value.clone()], vec![])
    }
}
/// PRIVATE_FUNCTIONS: source zip consumes left then right on each step and
/// retains arbitrary module replacements and iterator side effects.
fn source_zip(c: &Ctx<'_>, first: Value, second: Value) -> Result<(Value, Option<Value>)> {
    let zip = base::global_value(c, MODULE, "zip", Value::Builtin("zip"))?;
    if !matches!(zip, Value::Builtin("zip")) {
        return Ok((
            iter::of(c, &base::construct(c, &zip, vec![first, second], vec![])?)?,
            None,
        ));
    }
    let first = iter::of(c, &first)?;
    let second = iter::of(c, &second)?;
    Ok((first, Some(second)))
}

//! Shared-table operations of `sympy.polys.agca.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{base, generator, iter};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `add(self, d1, d2)`
pub static MODULEELEMENT_ADD: Op = Op::method(
    "ModuleElement.add",
    "sympy.polys.agca.modules.ModuleElement.add",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)],
    Ty::Any,
    moduleelement_add,
)
.borrow_objects();

pub fn moduleelement_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::raw_ops::binary(c, crate::Arith::Add, &a.value(1), &a.value(2))
}

/// `div(self, m, d)`
pub static MODULEELEMENT_DIV: Op = Op::method(
    "ModuleElement.div",
    "sympy.polys.agca.modules.ModuleElement.div",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("m", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    moduleelement_div,
)
.borrow_objects();

pub fn moduleelement_div(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    divide(c, &a.value(1), &a.value(2))
}

/// `eq(self, d1, d2)`
pub static MODULEELEMENT_EQ: Op = Op::method(
    "ModuleElement.eq",
    "sympy.polys.agca.modules.ModuleElement.eq",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)],
    Ty::Any,
    moduleelement_eq,
)
.borrow_objects();

pub fn moduleelement_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (left, right) = (a.value(1), a.value(2));
    if matches!(left, Value::Foreign(_)) || matches!(right, Value::Foreign(_)) {
        c.host.rich_compare("==", &left, &right)
    } else {
        crate::object::compare::rich_equal(c, &left, &right)
    }
}

/// `mul(self, m, d)`
pub static MODULEELEMENT_MUL: Op = Op::method(
    "ModuleElement.mul",
    "sympy.polys.agca.modules.ModuleElement.mul",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("m", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    moduleelement_mul,
)
.borrow_objects();

pub fn moduleelement_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    multiply(c, &a.value(1), &a.value(2))
}

crate::register_ops! {
    MODULEELEMENT_ADD,
    MODULEELEMENT_DIV,
    MODULEELEMENT_EQ,
    MODULEELEMENT_MUL,
    FREEMODULEELEMENT_ADD,
    FREEMODULEELEMENT_DIV,
    FREEMODULEELEMENT_MUL,
}

/// `add(self, d1, d2)`
pub static FREEMODULEELEMENT_ADD: Op = Op::method(
    "FreeModuleElement.add",
    "sympy.polys.agca.modules.FreeModuleElement.add",
    "FreeModuleElement",
    &[pos("self", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)],
    Ty::Any,
    freemoduleelement_add,
)
.borrow_objects();

pub fn freemoduleelement_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    mapped(c, a, Mapping::Add)
}

/// `div(self, d, p)`
pub static FREEMODULEELEMENT_DIV: Op = Op::method(
    "FreeModuleElement.div",
    "sympy.polys.agca.modules.FreeModuleElement.div",
    "FreeModuleElement",
    &[pos("self", Ty::Any), pos("d", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    freemoduleelement_div,
)
.borrow_objects();

pub fn freemoduleelement_div(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    mapped(c, a, Mapping::Div)
}

/// `mul(self, d, p)`
pub static FREEMODULEELEMENT_MUL: Op = Op::method(
    "FreeModuleElement.mul",
    "sympy.polys.agca.modules.FreeModuleElement.mul",
    "FreeModuleElement",
    &[pos("self", Ty::Any), pos("d", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    freemoduleelement_mul,
)
.borrow_objects();

pub fn freemoduleelement_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    mapped(c, a, Mapping::Mul)
}

// Reuse the existing scalar division kernel only after checking that both
// runtime numeric slots are canonical. Otherwise dispatch the caller's slots.
pub fn divide(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let (x, y) = (
        crate::raw_ops::operand(c, a, "__truediv__")?,
        crate::raw_ops::operand(c, b, "__rtruediv__")?,
    );
    if let (Some(x), Some(y)) = (x, y) {
        let native = Ctx::new(c.core, &crate::NativeHost);
        return crate::context::numeric_routing::quotient(&native, &x, &y);
    }
    c.host.binary_object("/", a, b)?.ok_or_else(|| {
        Error::Type(format!(
            "unsupported operand type(s) for /: '{}' and '{}'",
            c.host.type_name(a),
            c.host.type_name(b)
        ))
        .into()
    })
}

#[derive(Clone, Copy)]
pub enum Mapping {
    Add,
    Mul,
    Div,
}

pub fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    match iterator {
        Value::Iter(cell) => (cell.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(iterator),
    }
}

pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, "sympy.polys.agca.modules", name, Value::Builtin(name))
}

pub fn mapped(c: &Ctx<'_>, a: &Args, mapping: Mapping) -> Result<Value> {
    // Resolve tuple before constructing its generator argument, as Python does.
    let tuple = global(c, "tuple")?;
    let (left, right, custom_zip) = if matches!(mapping, Mapping::Add) {
        let zip = global(c, "zip")?;
        if matches!(zip, Value::Builtin("zip")) {
            (iter::of(c, &a.value(1))?, iter::of(c, &a.value(2))?, false)
        } else {
            let zipped = base::construct(c, &zip, vec![a.value(1), a.value(2)], vec![])?;
            (iter::of(c, &zipped)?, Value::None, true)
        }
    } else {
        (iter::of(c, &a.value(1))?, a.value(2), false)
    };
    let generated = generator::generator(vec![left, right], move |c, locals| {
        let Some(mut left) = next(c, &locals[0])? else {
            return Ok(None);
        };
        let right = if matches!(mapping, Mapping::Add) {
            if custom_zip {
                let pair = iter::items(c, &left)?;
                if pair.len() != 2 {
                    return Err(Error::InvalidArgument(if pair.len() < 2 {
                        format!(
                            "not enough values to unpack (expected 2, got {})",
                            pair.len()
                        )
                    } else {
                        "too many values to unpack (expected 2)".into()
                    })
                    .into());
                }
                left = pair[0].clone();
                pair[1].clone()
            } else {
                let Some(right) = next(c, &locals[1])? else {
                    return Ok(None);
                };
                right
            }
        } else {
            locals[1].clone()
        };
        Ok(Some(match mapping {
            Mapping::Add => crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)?,
            Mapping::Mul => multiply(c, &left, &right)?,
            Mapping::Div => divide(c, &left, &right)?,
        }))
    });
    if matches!(tuple, Value::Builtin("tuple")) {
        Ok(Value::Tuple(iter::items(c, &generated)?))
    } else {
        base::construct(c, &tuple, vec![generated], vec![])
    }
}

// The existing raw scalar helper deliberately handles only repetition by 2.
// These public data methods accept arbitrary sequence repetition counts.
pub fn multiply(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let x = crate::raw_ops::operand(c, a, "__mul__")?;
    let y = crate::raw_ops::operand(c, b, "__rmul__")?;
    if let (Some(x), Some(y)) = (&x, &y) {
        for (sequence, count) in [(x, y), (y, x)] {
            let items = match sequence {
                Value::List(items) | Value::Tuple(items) => Some(items.clone()),
                Value::Shared(_) => crate::object::list::of(sequence)
                    .map(|state| crate::object::list::items(&state))
                    .transpose()?,
                _ => None,
            };
            if !matches!(sequence, Value::Str(_)) && items.is_none() {
                continue;
            }
            let count = match count {
                Value::Int(n) => n.to_big(),
                Value::Bool(b) => num_bigint::BigInt::from(i64::from(*b)),
                Value::Expr(e) => match e.as_number() {
                    Some(bela_core::number::Number::Integer(n)) => n.to_big(),
                    _ => continue,
                },
                _ => continue,
            };
            use num_traits::ToPrimitive;
            let count = count.to_isize().ok_or_else(|| {
                Error::Overflow("cannot fit 'int' into an index-sized integer".into())
            })?;
            let count = if count.is_negative() {
                0
            } else {
                count as usize
            };
            if let Value::Str(text) = sequence {
                let size = text.len().checked_mul(count).ok_or(Error::Memory)?;
                let mut result = String::new();
                result.try_reserve(size).map_err(|_| Error::Memory)?;
                if !text.is_empty() {
                    for _ in 0..count {
                        result.push_str(text);
                    }
                }
                return Ok(Value::str(&result));
            }
            let items = items.expect("sequence checked");
            let size = items.len().checked_mul(count).ok_or(Error::Memory)?;
            let mut result = Vec::new();
            result.try_reserve(size).map_err(|_| Error::Memory)?;
            if !items.is_empty() {
                for _ in 0..count {
                    result.extend(items.iter().cloned());
                }
            }
            return Ok(if matches!(sequence, Value::Tuple(_)) {
                Value::Tuple(result)
            } else {
                Value::Shared(crate::object::list::new(result).object())
            });
        }
    }
    crate::raw_ops::binary(c, crate::Arith::Mul, a, b)
}

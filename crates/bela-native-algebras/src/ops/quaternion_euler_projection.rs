//! Euler angle extraction through live scalar functions and singularity tests.

use super::quaternion_wrappers11::{call, global, math_argument};
use crate::object::{attr, base, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::{Error, Special};

pub static QUATERNION_TO_EULER: Op = Op::method(
    "Quaternion.to_euler",
    "sympy.algebras.quaternion.Quaternion.to_euler",
    "Quaternion",
    &[
        pos("self", Ty::Any),
        pos("seq", Ty::Any),
        opt("angle_addition", Ty::Any, Lit::Bool(true)),
        opt("avoid_square_root", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    to_euler,
)
.borrow_objects();

pub fn constant(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let singleton = global(c, "S", Value::Builtin("S"))?;
    if matches!(singleton, Value::Builtin("S")) {
        return Ok(Value::Expr(if name == "Zero" {
            c.core.zero()
        } else {
            c.core.special(Special::Pi)
        }));
    }
    attr::get(c, &singleton, name)
}
pub fn binary(c: &Ctx<'_>, op: Arith, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, left)?, &math_argument(c, right)?)
}
pub fn inplace(c: &Ctx<'_>, op: Arith, left: Value, right: Value) -> Result<Value> {
    let result = if c.host.exports_containers() {
        c.host.inplace_operator(op.symbol(), &left, &right)?
    } else {
        slot::inplace(c, op.symbol(), &left, &right)?
    };
    match result {
        Some(value) => Ok(value),
        None => binary(c, op, left, right),
    }
}
pub fn divided(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    c.host
        .div(c.core, &math_argument(c, left)?, &math_argument(c, right)?)
}
pub fn sum_squares(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let left = binary(c, Arith::Mul, left.clone(), left.clone())?;
    let right = binary(c, Arith::Mul, right.clone(), right.clone())?;
    binary(c, Arith::Add, left, right)
}
pub fn difference_squares(
    c: &Ctx<'_>,
    first: &Value,
    second: &Value,
    third: &Value,
    fourth: &Value,
) -> Result<Value> {
    let total = sum_squares(c, first, second)?;
    let third = binary(c, Arith::Mul, third.clone(), third.clone())?;
    let total = binary(c, Arith::Sub, total, third)?;
    let fourth = binary(c, Arith::Mul, fourth.clone(), fourth.clone())?;
    binary(c, Arith::Sub, total, fourth)
}
pub fn zero_test(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let function = global(c, "is_eq", Value::Builtin("is_eq"))?;
    let zero = constant(c, "Zero")?;
    let result = if !c.host.exports_containers() && matches!(function, Value::Builtin("is_eq")) {
        bela_assumptions::relational::is_eq(&c.sympify_expr(value)?, &c.sympify_expr(&zero)?)
            .map_or(Value::None, Value::Bool)
    } else {
        call(c, &function, vec![value.clone(), zero])?
    };
    c.truthy(&result)
}
pub fn axis_index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    if c.host.exports_containers() {
        let index = attr::call(c, &Value::str("xyz"), "index", vec![value.clone()])?;
        return Ok(c.index(&index, "axis")? as usize + 1);
    }
    if let Value::Str(text) = value {
        return "xyz"
            .find(text.as_ref())
            .map(|index| index + 1)
            .ok_or_else(|| Error::InvalidArgument("substring not found".into()).into());
    }
    Err(Error::Type("must be str".into()).into())
}
pub fn set(c: &Ctx<'_>, angles: &Value, index: usize, value: Value) -> Result<()> {
    slot::set_item(c, angles, Value::int_u64(index as u64), value)
}
pub fn two_times(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    binary(c, Arith::Mul, Value::int(2), value.clone())
}
pub fn atan(c: &Ctx<'_>, y: &Value, x: &Value) -> Result<Value> {
    let function = global(c, "atan2", Value::Class("atan2".into()))?;
    call(c, &function, vec![y.clone(), x.clone()])
}
pub fn to_euler(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let this = args.value(0);
    if c.truthy(&attr::call(c, &this, "is_zero_quaternion", vec![])?)? {
        return Err(
            Error::InvalidArgument("Cannot convert a quaternion with norm 0.".into()).into(),
        );
    }
    let angles = Value::Shared(list::new(vec![Value::int(0); 3]).object());
    let seq = args.value(1);
    let extrinsic = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "_is_extrinsic",
        vec![seq.clone()],
        vec![],
        |c, values| {
            c.host
                .call_operation(c, &super::quaternion_euler::IS_EXTRINSIC, values)
        },
    )?;
    let axes = super::quaternion_euler::unpack(c, &super::quaternion_euler::lower(c, &seq)?)?;
    let mut i = axis_index(c, &axes[0])?;
    let j = axis_index(c, &axes[1])?;
    let mut k = axis_index(c, &axes[2])?;
    if !c.truthy(&extrinsic)? {
        std::mem::swap(&mut i, &mut k);
    }
    let symmetric = i == k;
    if symmetric {
        k = 6 - i - j;
    }
    let sign = ((i as i64 - j as i64) * (j as i64 - k as i64) * (k as i64 - i as i64)) / 2;
    let elements = [
        attr::get(c, &this, "a")?,
        attr::get(c, &this, "b")?,
        attr::get(c, &this, "c")?,
        attr::get(c, &this, "d")?,
    ];
    let (mut a, mut b, mut third) = (
        elements[0].clone(),
        elements[i].clone(),
        elements[j].clone(),
    );
    let mut d = binary(c, Arith::Mul, elements[k].clone(), Value::int(sign))?;
    if !symmetric {
        let next_a = binary(c, Arith::Sub, a.clone(), third.clone())?;
        let next_b = binary(c, Arith::Add, b.clone(), d.clone())?;
        let next_c = binary(c, Arith::Add, third.clone(), a)?;
        let next_d = binary(c, Arith::Sub, d, b)?;
        (a, b, third, d) = (next_a, next_b, next_c, next_d);
    }
    if c.truthy(&args.value(3))? {
        let norm = attr::call(c, &this, "norm", vec![])?;
        let mut n2 = raw_ops::square(c, &math_argument(c, norm)?)?;
        if !symmetric {
            n2 = two_times(c, &n2)?;
        }
        let function = if symmetric {
            global(c, "acos", Value::Class("acos".into()))?
        } else {
            global(c, "asin", Value::Class("asin".into()))?
        };
        let numerator = if symmetric {
            difference_squares(c, &a, &b, &third, &d)?
        } else {
            difference_squares(c, &third, &d, &a, &b)?
        };
        let quotient = divided(c, numerator, n2)?;
        set(c, &angles, 1, call(c, &function, vec![quotient])?)?;
    } else {
        let function = global(c, "atan2", Value::Class("atan2".into()))?;
        let sqrt = global(c, "sqrt", Value::Builtin("sqrt"))?;
        let numerator = sum_squares(c, &third, &d)?;
        let numerator = call(c, &sqrt, vec![numerator])?;
        let sqrt = global(c, "sqrt", Value::Builtin("sqrt"))?;
        let denominator = sum_squares(c, &a, &b)?;
        let denominator = call(c, &sqrt, vec![denominator])?;
        let middle = call(c, &function, vec![numerator, denominator])?;
        set(c, &angles, 1, two_times(c, &middle)?)?;
        if !symmetric {
            let middle = slot::get_item(c, &angles, &Value::int(1))?;
            let shift = divided(c, constant(c, "Pi")?, Value::int(2))?;
            set(c, &angles, 1, inplace(c, Arith::Sub, middle, shift)?)?;
        }
    }
    let mut case = 0;
    if zero_test(c, &third)? && zero_test(c, &d)? {
        case = 1;
    }
    if zero_test(c, &a)? && zero_test(c, &b)? {
        case = 2;
    }
    if case == 0 {
        if c.truthy(&args.value(2))? {
            let first = atan(c, &b, &a)?;
            let second = atan(c, &d, &third)?;
            set(c, &angles, 0, binary(c, Arith::Add, first, second)?)?;
            let first = atan(c, &b, &a)?;
            let second = atan(c, &d, &third)?;
            set(c, &angles, 2, binary(c, Arith::Sub, first, second)?)?;
        } else {
            for (index, positive) in [(0, true), (2, false)] {
                let function = global(c, "atan2", Value::Class("atan2".into()))?;
                let left = binary(c, Arith::Mul, b.clone(), third.clone())?;
                let right = binary(c, Arith::Mul, a.clone(), d.clone())?;
                let numerator = binary(
                    c,
                    if positive { Arith::Add } else { Arith::Sub },
                    left,
                    right,
                )?;
                let left = binary(c, Arith::Mul, a.clone(), third.clone())?;
                let right = binary(c, Arith::Mul, b.clone(), d.clone())?;
                let denominator = binary(
                    c,
                    if positive { Arith::Sub } else { Arith::Add },
                    left,
                    right,
                )?;
                set(
                    c,
                    &angles,
                    index,
                    call(c, &function, vec![numerator, denominator])?,
                )?;
            }
        }
    } else {
        let zero = constant(c, "Zero")?;
        let index = 2 * usize::from(!c.truthy(&extrinsic)?);
        set(c, &angles, index, zero)?;
        let angle = if case == 1 {
            atan(c, &b, &a)?
        } else {
            atan(c, &d, &third)?
        };
        let angle = two_times(c, &angle)?;
        let index = two_times(c, &extrinsic)?;
        slot::set_item(c, &angles, index, angle)?;
        if case == 2 {
            let index = two_times(c, &extrinsic)?;
            let angle = slot::get_item(c, &angles, &index)?;
            let factor = Value::int(if c.truthy(&extrinsic)? { -1 } else { 1 });
            slot::set_item(c, &angles, index, inplace(c, Arith::Mul, angle, factor)?)?;
        }
    }
    if !symmetric {
        let angle = slot::get_item(c, &angles, &Value::int(0))?;
        set(
            c,
            &angles,
            0,
            inplace(c, Arith::Mul, angle, Value::int(sign))?,
        )?;
    }
    let mut values = crate::object::iter::items(c, &angles)?;
    if c.truthy(&extrinsic)? {
        values.reverse();
    }
    Ok(Value::Tuple(values))
}

crate::register_ops! { QUATERNION_TO_EULER, }

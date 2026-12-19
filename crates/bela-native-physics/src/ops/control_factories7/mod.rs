//! Control factories: common arithmetic and real constructor metadata.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{opt, pos};
use crate::{Args, Ctx, Lit, Op, Result, Ty, Value};
use std::sync::Arc;
use bela_core::{Error, Node, Special};
use bela_physics::control::ControlClass;

// prep-N5: shared scalar/Expr protocol mechanics, no physics owner dependency.
pub use crate::arithmetic::{ordinary, arithmetic};
fn reverse(ctx: &Ctx<'_>, value: &Value) -> Result<Value> {
    let key = Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::int(-1),
        original: None,
    }));
    ctx.host.item_object(ctx, value, &key)
}
fn construct(ctx: &Ctx<'_>, args: &[Value]) -> Result<Value> {
    let num = ctx.strict_sympify(&args[0])?;
    let den = ctx.strict_sympify(&args[1])?;
    let borrowed = ctx.host.native_expression(&args[2])?;
    let var = if let Some(var) = borrowed.filter(|value| matches!(value.node(), Node::Symbol(_))) {
        var
    } else {
        if !ctx
            .host
            .instance_of(&args[2], &Value::Class("Symbol".into()))?
        {
            return Err(Error::Type("Variable input must be a Symbol.".into()).into());
        }
        ctx.basic(&args[2])?
    };
    Ok(Value::Expr(ctx.core.control_new(
        ControlClass::TransferFunction,
        vec![num, den, var],
    )?))
}
pub fn finish(ctx: &Ctx<'_>, class: &Value, num: Value, den: Value, var: Value) -> Result<Value> {
    ctx.host.construct_control_expression(
        ctx,
        class,
        "TransferFunction",
        &[num, den, var],
        construct,
    )
}
fn zero_denominator() -> crate::NativeError {
    Error::ZeroDivision("TransferFunction cannot have a zero denominator.".into()).into()
}
fn coefficients(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let nums = reverse(ctx, &args.value(1))?;
    let dens = reverse(ctx, &args.value(2))?;
    let var = args.value(3);
    let mut powers = Vec::new();
    for values in [&nums, &dens] {
        let count = ctx.host.sequence_len(values)?;
        powers.push(
            (0..count)
                .map(|i| arithmetic(ctx, "**", &var, &Value::int(i as i64)))
                .collect::<Result<Vec<_>>>()?,
        );
    }
    let mut sums = Vec::new();
    for (values, powers) in [nums, dens].into_iter().zip(powers) {
        let mut sum = Value::int(0);
        let iterator = ctx.host.iterator(&values)?;
        let mut powers = powers.into_iter();
        while let Some(value) = ctx.host.next_item(&iterator)? {
            let Some(power) = powers.next() else {
                break;
            };
            sum = arithmetic(ctx, "+", &sum, &arithmetic(ctx, "*", &value, &power)?)?;
        }
        sums.push(sum);
    }
    if ctx.host.eq(&sums[1], &Value::int(0))? {
        return Err(zero_denominator());
    }
    finish(ctx, &args.value(0), sums[0].clone(), sums[1].clone(), var)
}
fn zpk(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let var = args.value(4);
    let mut products = Vec::new();
    for index in [1, 2] {
        let mut product = Value::int(1);
        let iterator = ctx.host.iterator(&args.value(index))?;
        while let Some(root) = ctx.host.next_item(&iterator)? {
            let factor = arithmetic(ctx, "-", &var, &root)?;
            product = if ordinary(ctx, &product)?.is_none()
                && !matches!(product, Value::Int(_) | Value::Float(_))
            {
                match ctx.host.inplace_operator("*", &product, &factor)? {
                    Some(value) => value,
                    None => arithmetic(ctx, "*", &product, &factor)?,
                }
            } else {
                arithmetic(ctx, "*", &product, &factor)?
            };
        }
        products.push(product);
    }
    finish(
        ctx,
        &args.value(0),
        arithmetic(ctx, "*", &args.value(3), &products[0])?,
        products[1].clone(),
        var,
    )
}
fn rational(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let expression = Value::Expr(ctx.strict_sympify(&args.value(1))?);
    let var = if args.value(2).is_none() {
        if ordinary(ctx, &expression)?.is_some() {
            Value::Expr(ctx.core.control_tf_rational_var(&ctx.basic(&expression)?)?)
        } else {
            let symbols = ctx.host.get_attr(&expression, "free_symbols")?;
            match ctx.host.sequence_len(&symbols)? {
                1 => {
                    let iterator = ctx.host.iterator(&symbols)?;
                    ctx.host.next_item(&iterator)?.ok_or_else(|| {
                        Error::InvalidArgument("free_symbols changed during iteration".into())
                    })?
                }
                count => {
                    let text = if count == 0 {
                        "Positional argument `var` not found in the TransferFunction defined. Specify it manually.".to_string()
                    } else {
                        format!(
                            "Conflicting values found for positional argument `var` ({}). Specify it manually.",
                            ctx.host.to_str(&symbols)?
                        )
                    };
                    return Err(Error::InvalidArgument(
                        bela_core::error_text::filldedent(&text),
                    )
                    .into());
                }
            }
        }
    } else {
        args.value(2)
    };
    let (num, den) = if let Some(expr) = ordinary(ctx, &expression)? {
        let (num, den) = ctx.core.numer_denom(&expr)?;
        (Value::Expr(num), Value::Expr(den))
    } else {
        let pair = ctx
            .host
            .call_method(&expression, "as_numer_denom", vec![], vec![])?;
        (
            ctx.host.item_object(ctx, &pair, &Value::int(0))?,
            ctx.host.item_object(ctx, &pair, &Value::int(1))?,
        )
    };
    if ctx.host.eq(&den, &Value::int(0))? {
        return Err(zero_denominator());
    }
    let has_zoo = if let Some(num) = ordinary(ctx, &num)? {
        bela_core::traverse::post_order(&[num])
            .iter()
            .any(|e| matches!(e.node(), Node::Special(Special::ComplexInfinity)))
    } else {
        ctx.host.truthy(&ctx.host.call_method(
            &num,
            "has",
            vec![Value::Expr(ctx.core.special(Special::ComplexInfinity))],
            vec![],
        )?)?
    };
    if has_zoo {
        return Err(zero_denominator());
    }
    finish(ctx, &args.value(0), num, den, var)
}

pub static COEFFICIENTS: Op = Op::method(
    "TransferFunction.from_coeff_lists",
    "sympy.physics.control.lti.TransferFunction.from_coeff_lists",
    "TransferFunction",
    &[
        pos("cls", Ty::Any),
        pos("num_list", Ty::Any),
        pos("den_list", Ty::Any),
        pos("var", Ty::Any),
    ],
    Ty::Any,
    coefficients,
)
.classmethod()
.borrow_objects();
pub static ZPK: Op = Op::method(
    "TransferFunction.from_zpk",
    "sympy.physics.control.lti.TransferFunction.from_zpk",
    "TransferFunction",
    &[
        pos("cls", Ty::Any),
        pos("zeros", Ty::Any),
        pos("poles", Ty::Any),
        pos("gain", Ty::Any),
        pos("var", Ty::Any),
    ],
    Ty::Any,
    zpk,
)
.classmethod()
.borrow_objects();
pub static RATIONAL: Op = Op::method(
    "TransferFunction.from_rational_expression",
    "sympy.physics.control.lti.TransferFunction.from_rational_expression",
    "TransferFunction",
    &[
        pos("cls", Ty::Any),
        pos("expr", Ty::Any),
        opt("var", Ty::Any, Lit::None),
    ],
    Ty::Any,
    rational,
)
.classmethod()
.borrow_objects();

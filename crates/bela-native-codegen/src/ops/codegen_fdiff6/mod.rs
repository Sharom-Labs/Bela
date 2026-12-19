//! Code-generation function derivatives using the existing function kernel.
//! Only argument selection and live argument metadata are handled here.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Func};

macro_rules! derivative {
    ($op:ident, $module:literal, $name:literal, $func:ident, $arity:expr) => {
        pub static $op: Op = Op::method(
            concat!($name, ".fdiff"),
            concat!("sympy.codegen.", $module, ".", $name, ".fdiff"),
            $name,
            &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
            Ty::Any,
            |c, a| derivative(c, a, Func::$func, $arity),
        )
        .borrow_objects();
    };
}
derivative!(EXPM1, "cfunctions", "expm1", Expm1, 1);
derivative!(LOG1P, "cfunctions", "log1p", Log1p, 1);
derivative!(LOG2, "cfunctions", "log2", Log2, 1);
derivative!(LOG10, "cfunctions", "log10", Log10, 1);
derivative!(SQRT, "cfunctions", "Sqrt", CSqrt, 1);
derivative!(CBRT, "cfunctions", "Cbrt", CCbrt, 1);
derivative!(LOGADDEXP, "numpy_nodes", "logaddexp", Logaddexp, 2);
derivative!(LOGADDEXP2, "numpy_nodes", "logaddexp2", Logaddexp2, 2);
derivative!(COSM1, "scipy_nodes", "cosm1", Cosm1, 1);
derivative!(POWM1, "scipy_nodes", "powm1", Powm1, 2);

fn derivative(c: &Ctx<'_>, a: &Args, f: Func, arity: usize) -> Result<Value> {
    let this = a.value(0);
    let given = a.value(1);
    // Source compares to argument numbers, rather than applying __index__:
    // builtin 1.0 is accepted, while symbolic Float(1.0) is not.
    let mut position = None;
    for i in 1..=arity {
        if c.host.eq(&given, &Value::int(i as i64))? {
            position = Some(i - 1);
            break;
        }
    }
    let Some(position) = position else {
        return Err(Error::InvalidArgument(format!(
            "{}{} for Function {}",
            bela_core::ARGUMENT_INDEX_ERROR,
            c.host.to_str(&given)?,
            c.host.to_str(&this)?,
        ))
        .into());
    };
    let mut args = match c.host.args_of(&this)? {
        Some(args) => args
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?,
        None => c.sympify_expr(&this)?.args().to_vec(),
    };
    match f {
        Func::Expm1 | Func::Cosm1 if args.len() != 1 => {
            let target = if f == Func::Expm1 {
                Func::Exp
            } else {
                Func::Sin
            };
            return Ok(Value::Expr(c.core.func(target, &args)?));
        }
        Func::Logaddexp | Func::Logaddexp2 if args.len() != 2 => {
            let message = if args.len() > 2 {
                "too many values to unpack (expected 2)".into()
            } else {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    args.len()
                )
            };
            return Err(Error::InvalidArgument(message).into());
        }
        _ => {
            if args.len() < arity {
                return Err(Error::Index("tuple index out of range".into()).into());
            }
            args.truncate(arity);
        }
    }
    let expression = c.core.func_unevaluated(f, &args)?;
    Ok(Value::Expr(c.detached(|| {
        c.core.function_fdiff(&expression, position)
    })?))
}

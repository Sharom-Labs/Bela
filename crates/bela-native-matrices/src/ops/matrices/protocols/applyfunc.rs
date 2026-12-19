//! `MatrixExpr.applyfunc(func)`: `ElementwiseApplyFunction(func, self)`,
//! with SymPy's constructor steps (`applyfunc.py`) over the host's
//! callables: a 1x1 matrix whose function returns a matrix expression
//! gives that result; a plain callable becomes `Lambda(d, func(d))`; a
//! function class must accept one argument and is wrapped the same way.

use bela_matrices::expressions::{self as mx};
use bela_matrices::expressions::MatClass;
use bela_core::{Error, Expr};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

fn value_error(m: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m))
}

/// `isinstance(f, FunctionClass)`: a built-in class natively, the host's
/// `is_Function` flag on a class otherwise.
fn is_function_class(ctx: &Ctx<'_>, f: &Value) -> bool {
    match f {
        Value::Class(name) => bela_core::Func::from_name(name).is_some(),
        Value::Foreign(_) => ctx.host.is_type(f) && ctx.host.flag(f, "is_Function"),
        _ => false,
    }
}

fn is_lambda(f: &Value) -> bool {
    matches!(f, Value::Expr(e) if bela_core::lambda::is_lambda(e))
}

/// `1 in function.nargs` of a function class.
fn accepts_one(ctx: &Ctx<'_>, f: &Value) -> Result<bool> {
    match f {
        Value::Class(name) => Ok(bela_core::Func::from_name(name)
            .is_some_and(|func| func.arity() <= 1 && 1 <= func.max_arity())),
        _ => {
            let nargs = ctx.host.get_method(f, "nargs")?;
            let has = ctx
                .host
                .call_method(&nargs, "__contains__", vec![Value::int(1)], vec![])?;
            ctx.truthy(&has)
        }
    }
}

/// `str(f)`: a function class prints its name.
fn text(ctx: &Ctx<'_>, f: &Value) -> Result<String> {
    match f {
        Value::Class(name) => Ok(name.to_string()),
        _ => ctx.host.to_str(f),
    }
}

/// `f(x)`; Python's `TypeError` for a value of a builtin kind that is not
/// callable.
fn call1(ctx: &Ctx<'_>, f: &Value, x: Value) -> Result<Value> {
    if let Value::None
    | Value::Bool(_)
    | Value::Int(_)
    | Value::Float(_)
    | Value::Str(_)
    | Value::List(_)
    | Value::Tuple(_)
    | Value::Dict(_)
    | Value::Set(_)
    | Value::FrozenSet(_) = f
    {
        return Err(NativeError::Core(Error::Type(format!(
            "'{}' object is not callable",
            f.builtin_type_name().unwrap_or("object")
        ))));
    }
    ctx.call_value(f, vec![x])
}

/// `Lambda(d, f(d))` with `d = Dummy('d')`.
fn wrap(ctx: &Ctx<'_>, f: &Value) -> Result<Value> {
    let d = ctx.core.dummy(Some("d"), &[], None)?;
    let body = call1(ctx, f, Value::Expr(d.clone()))?;
    let body = ctx.sympify_expr(&body)?;
    Ok(Value::Expr(ctx.core.lambda1(&d, &body)?))
}

/// `ElementwiseApplyFunction(function, expr)`.
pub fn elementwise_apply(ctx: &Ctx<'_>, function: &Value, expr: &Expr) -> Result<Value> {
    if !mx::is_matrix(expr) {
        return Err(value_error(format!(
            "{} must be a matrix instance.",
            bela_core::display::to_str_checked(expr)?
        )));
    }
    let one = ctx.core.one();
    if mx::shape(expr)? == (one.clone(), one) {
        let ret = call1(ctx, function, Value::Expr(expr.clone()))?;
        if let Value::Expr(r) = &ret
            && mx::is_matrix(r)
        {
            return Ok(ret);
        }
    }
    let mut function = function.clone();
    if !(is_function_class(ctx, &function) || is_lambda(&function)) {
        function = wrap(ctx, &function)?;
    }
    if !matches!(function, Value::Class(_)) && !is_function_class(ctx, &function) {
        function = ctx.sympify(&function)?;
    }
    if !(is_function_class(ctx, &function) || is_lambda(&function)) {
        return Err(value_error(format!(
            "{} should be compatible with SymPy function classes.",
            text(ctx, &function)?
        )));
    }
    if !is_lambda(&function) {
        if !accepts_one(ctx, &function)? {
            return Err(value_error(format!(
                "{} should be able to accept 1 arguments.",
                text(ctx, &function)?
            )));
        }
        function = wrap(ctx, &function)?;
    }
    let Value::Expr(f) = function else {
        unreachable!("a Lambda")
    };
    Ok(Value::Expr(mx::new::construct(
        ctx.core,
        MatClass::ElementwiseApplyFunction,
        vec![f, expr.clone()],
        mx::new::Options::default(),
    )?))
}

pub static MATEXPR_APPLYFUNC: Op = Op::method(
    "MatrixExpr.applyfunc",
    "sympy.matrices.expressions.matexpr.MatrixExpr.applyfunc",
    "MatrixExpr",
    &[pos("self", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let expr = ctx.strict_sympify(&a.value(0))?;
        elementwise_apply(ctx, &a.value(1), &expr)
    },
);

/// `ElementwiseApplyFunction(function, expr)`, the constructor (outside the
/// coverage denominator, as the other `__new__`s).
pub static ELEMENTWISE_APPLY_NEW: Op = Op::method(
    "ElementwiseApplyFunction.__new__",
    "sympy.matrices.expressions.applyfunc.ElementwiseApplyFunction.__new__",
    "ElementwiseApplyFunction",
    &[
        pos("cls", Ty::Any),
        pos("function", Ty::Any),
        pos("expr", Ty::Any),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let expr = ctx.strict_sympify(&a.value(2))?;
        elementwise_apply(ctx, &a.value(1), &expr)
    },
);

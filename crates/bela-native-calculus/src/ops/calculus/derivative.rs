//! `diff`, `Expr.diff`, `BooleanFunction.diff` and `Quaternion.diff`: SymPy's
//! `_derivative_dispatch` and `Derivative.__new__` over values (the
//! `(variable, count)` forms, the array types going to `ArrayDerivative`).

use bela_core::{Compound, Error, Expr, Node, Number};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;

pub static DIFF: Op = Op::function(
    "diff",
    "sympy.core.function.diff",
    &[
        pos("f", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    diff,
);
pub static EXPR_DIFF: Op = Op::method(
    "Expr.diff",
    "sympy.core.expr.Expr.diff",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("symbols", Ty::Any),
        varkw("assumptions"),
    ],
    Ty::Any,
    expr_diff,
);
pub static BOOLEAN_DIFF: Op = Op::method(
    "BooleanFunction.diff",
    "sympy.logic.boolalg.BooleanFunction.diff",
    "BooleanFunction",
    &[
        pos("self", Ty::Basic),
        varargs("symbols", Ty::Any),
        varkw("assumptions"),
    ],
    Ty::Any,
    boolean_diff,
);
pub static QUATERNION_DIFF: Op = Op::method(
    "Quaternion.diff",
    "sympy.algebras.quaternion.Quaternion.diff",
    "Quaternion",
    &[
        pos("self", Ty::Basic),
        varargs("symbols", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    quaternion_diff,
);

pub use crate::context::options::option;

/// `kwargs.setdefault(name, value)`.
fn set_default(kwargs: &mut Vec<(String, Value)>, name: &str, value: Value) {
    if option(kwargs, name).is_none() {
        kwargs.push((name.to_owned(), value));
    }
}

/// `diff(f, *symbols, **kwargs)`: `f.diff(*symbols, **kwargs)` when `f`
/// has a `diff` method, else `_derivative_dispatch(f, *symbols,
/// evaluate=True, **kwargs)`.
fn diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = ctx.own_expression(a.value(0))?;
    let (symbols, mut kwargs) = (a.varargs.clone(), a.varkw.clone());
    // A retained Basic-backed instance (a C caller's Quaternion handle) has
    // its class's own `diff` too: dispatch on its expression projection.
    if crate::object::instance::of(&f).is_some()
        && let Ok(e) = ctx.convert(&f)
        && matches!(e.node(), Node::Opaque(c, _) if c.name() == "Quaternion")
    {
        return quaternion_diff(ctx, a);
    }
    // The classes whose own `diff` the table serves.
    if let Value::Expr(e) = &f {
        match e.node() {
            Node::Opaque(c, _) if c.name() == "Quaternion" => return quaternion_diff(ctx, a),
            Node::Compound(
                Compound::And
                | Compound::Or
                | Compound::Not
                | Compound::Xor
                | Compound::Implies
                | Compound::Equivalent
                | Compound::Nand
                | Compound::Nor
                | Compound::Xnor
                | Compound::ITE,
                _,
            ) => return boolean_diff(ctx, a),
            _ => {}
        }
    }
    if matches!(f, Value::Expr(_)) && !ctx.host.overrides(&f, "diff") {
        set_default(&mut kwargs, "evaluate", Value::Bool(true));
        return derivative_dispatch(ctx, f, symbols, kwargs);
    }
    if ctx.host.has_attr(&f, "diff") {
        return ctx.host.call_method(&f, "diff", symbols, kwargs);
    }
    set_default(&mut kwargs, "evaluate", Value::Bool(true));
    derivative_dispatch(ctx, f, symbols, kwargs)
}

/// `Expr.diff(self, *symbols, **assumptions)`.
fn expr_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut kwargs = a.varkw.clone();
    set_default(&mut kwargs, "evaluate", Value::Bool(true));
    derivative_dispatch(ctx, a.value(0), a.varargs.clone(), kwargs)
}

/// `BooleanFunction.diff(self, *symbols, **assumptions)`:
/// `Derivative(self, *symbols, **assumptions)`, evaluated by default.
fn boolean_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut kwargs = a.varkw.clone();
    set_default(&mut kwargs, "evaluate", Value::Bool(true));
    derivative_new(ctx, a.value(0), a.varargs.clone(), kwargs, true)
}

/// `Quaternion.diff(self, *symbols, **kwargs)`: the quaternion of the
/// components' derivatives (`self.func(*[a.diff(...) for a in
/// self.args])`), evaluated by default.
fn quaternion_diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `self.func(...)`: a new Quaternion from the receiver's projection
    // (a retained instance's own state is not carried over).
    let q = Value::Expr(ctx.convert(&a.value(0))?);
    let mut kwargs = a.varkw.clone();
    set_default(&mut kwargs, "evaluate", Value::Bool(true));
    let parts = ctx.convert(&q)?.args().to_vec();
    let mut out = Vec::with_capacity(parts.len());
    for p in parts {
        let p = Value::Expr(p);
        out.push(if ctx.host.overrides(&p, "diff") {
            ctx.host
                .call_method(&p, "diff", a.varargs.clone(), kwargs.clone())?
        } else {
            derivative_dispatch(ctx, p, a.varargs.clone(), kwargs.clone())?
        });
    }
    ctx.host.rebuild(ctx.core, &q, out)
}

/// The items of a tuple, list or `Tuple` (None for any other value).
fn sequence_items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Tuple(xs) | Value::List(xs) => Some(xs.clone()),
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, items) => {
                Some(items.iter().cloned().map(Value::Expr).collect())
            }
            _ => None,
        },
        _ => None,
    }
}

/// Whether `v` is one of `_derivative_dispatch`'s array types: a matrix,
/// matrix expression or N-dim array (and, with `sequences`, a list,
/// tuple or `Tuple`).
fn is_array_type(ctx: &Ctx<'_>, v: &Value, sequences: bool) -> bool {
    match v {
        Value::List(_) | Value::Tuple(_) => sequences,
        value if crate::owner::native_result(&value) => true,
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, _) => sequences,
            Node::Opaque(..) => ctx.host.is_array_object(v),
            _ => bela_matrices::is_matrix(e),
        },
        Value::Foreign(_) => ctx.host.is_array_object(v),
        _ => false,
    }
}

/// `ArrayDerivative(expr, *variables, **kwargs)`.
fn array_derivative(
    ctx: &Ctx<'_>,
    expr: Value,
    variables: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let mut args = vec![expr];
    args.extend(variables);
    ctx.host.call_function(
        "sympy_bela.tensor.array.array_derivatives",
        "ArrayDerivative",
        args,
        kwargs,
    )
}

/// SymPy's `_derivative_dispatch(expr, *variables, **kwargs)`: an
/// `ArrayDerivative` when `expr` or a variable (the first item of a
/// sequence) is an array type, else `Derivative(expr, *variables,
/// **kwargs)`.
pub fn derivative_dispatch(
    ctx: &Ctx<'_>,
    expr: Value,
    variables: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let mut array = is_array_type(ctx, &expr, true);
    if !array {
        for v in &variables {
            let first = match sequence_items(v) {
                Some(items) => match items.into_iter().next() {
                    Some(x) => x,
                    None => {
                        return Err(NativeError::Core(Error::Index(
                            "tuple index out of range".into(),
                        )));
                    }
                },
                None => v.clone(),
            };
            if is_array_type(ctx, &first, true) {
                array = true;
                break;
            }
        }
    }
    if array {
        return array_derivative(ctx, expr, variables, kwargs);
    }
    derivative_new(ctx, expr, variables, kwargs, true)
}

/// `a, b = v` for a sequence's items.
fn pair(items: Vec<Value>) -> Result<(Value, Value)> {
    match <[Value; 2]>::try_from(items) {
        Ok([a, b]) => Ok((a, b)),
        Err(items) if items.len() > 2 => Err(NativeError::Core(Error::InvalidArgument(format!(
            "too many values to unpack (expected 2, got {})",
            items.len()
        )))),
        Err(items) => Err(NativeError::Core(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {})",
            items.len()
        )))),
    }
}

/// The `(variable, count)` pairs of `Derivative(expr, *variables)`: each
/// variable is `x`, `(x, n)`, or `x` followed by its count `n`; a zero
/// count drops the variable.
pub fn variable_counts(ctx: &Ctx<'_>, variables: &[Value]) -> Result<Vec<(Expr, Expr)>> {
    let mut vc: Vec<(Expr, Expr)> = Vec::with_capacity(variables.len());
    for (i, v) in variables.iter().enumerate() {
        if ctx.host.type_name(v) == "UndefinedFunction" {
            return Err(NativeError::Core(Error::Type(format!(
                "cannot differentiate wrt UndefinedFunction: {}",
                ctx.host.to_str(v)?
            ))));
        }
        if let Some(items) = sequence_items(v) {
            if items.is_empty() {
                continue;
            }
            let (v, count) = pair(items)?;
            let (v, count) = (ctx.sympify_expr(&v)?, ctx.sympify_expr(&count)?);
            if !count.is_zero() {
                vc.push((v, count));
            }
            continue;
        }
        let v = ctx.sympify_expr(v)?;
        if !matches!(v.node(), Node::Number(Number::Integer(_))) {
            vc.push((v, ctx.core.integer(1)));
            continue;
        }
        if i == 0 {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "First variable cannot be a number: {}",
                ctx.host.to_str(&Value::Expr(v))?
            ))));
        }
        let Some((prev, count)) = vc.last().cloned() else {
            return Err(NativeError::Core(Error::Index(
                "list index out of range".into(),
            )));
        };
        if !count.is_one() {
            let shown = |e: Expr| ctx.host.repr(&Value::Expr(e));
            return Err(NativeError::Core(Error::Type(format!(
                "tuple ({}, {}) followed by number {}",
                shown(prev)?,
                shown(count)?,
                shown(v)?
            ))));
        }
        if v.is_zero() {
            vc.pop();
        } else if let Some(last) = vc.last_mut() {
            last.1 = v;
        }
    }
    Ok(vc)
}

/// `Derivative.__new__(cls, expr, *variables, **kwargs)` (`derivative`:
/// `cls` is `Derivative` itself, whose array-typed arguments go to
/// `ArrayDerivative`): `evaluate` (default False) and `simplify` (default
/// True) from `kwargs`; without variables, with respect to the one free
/// symbol of `expr`.
pub fn derivative_new(
    ctx: &Ctx<'_>,
    expr: Value,
    mut variables: Vec<Value>,
    kwargs: Vec<(String, Value)>,
    derivative: bool,
) -> Result<Value> {
    let evaluate = option(&kwargs, "evaluate").cloned();
    if let Some(ev) = &evaluate
        && ctx.truthy(ev).unwrap_or(false)
        && let Some(r) = ctx.host.derivative_hook(&expr, &variables)?
    {
        return Ok(r);
    }
    let expr = ctx.sympify(&expr)?;
    let e = ctx.convert(&expr)?;
    if variables.is_empty() {
        let free = ctx.core.free_symbols(&e);
        if free.len() != 1 {
            if bela_core::assume::is_number(&e) {
                return Ok(Value::Expr(ctx.core.integer(0)));
            }
            let shown = ctx.host.to_str(&expr)?;
            let fill = bela_core::error_text::filldedent;
            return Err(NativeError::Core(Error::InvalidArgument(fill(
                &if free.is_empty() {
                    format!(
                        "Since there are no variables in the expression, the variable(s) of \
                     differentiation must be supplied to differentiate {shown}"
                    )
                } else {
                    format!(
                        "Since there is more than one variable in the expression, the variable(s) \
                     of differentiation must be supplied to differentiate {shown}"
                    )
                },
            ))));
        }
        variables = free.into_iter().map(Value::Expr).collect();
    }
    let vc = variable_counts(ctx, &variables)?;
    // Master #25150: direct construction uses the same array-aware binding
    // as Expr.diff, including unevaluated derivatives.
    if derivative {
        let array = is_array_type(ctx, &expr, false)
            || vc
                .iter()
                .any(|(v, _)| is_array_type(ctx, &Value::Expr(v.clone()), false));
        if array {
            return array_derivative(ctx, expr, variables, kwargs);
        }
    }
    let evaluate = match &evaluate {
        Some(v) => ctx.truthy(v)?,
        None => false,
    };
    let simplify = match option(&kwargs, "simplify") {
        Some(v) => ctx.truthy(v)?,
        None => true,
    };
    let c = ctx.core;
    let r = ctx.detached(|| c.derivative_simplify(&e, &vc, evaluate, simplify))?;
    Ok(Value::Expr(r))
}

bela_native_base::independent_call!(
    DIFF_MANY,
    "diff_many",
    DIFF,
    Some(128),
    diff_request,
    "diff",
    ">>> from sympy_bela import diff_many\n\
     >>> from sympy_bela.sympy import sin, symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> diff_many([x**2, sin(x)], x)\n\
     [2*x, cos(x)]\n"
);
crate::register_ops! { DIFF_MANY }

fn diff_request(ctx: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    fn symbol(v: &Value) -> bool {
        matches!(v, Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) && !e.needs_host())
    }
    let Some(v @ Value::Expr(e)) = a.given(0) else {
        return false;
    };
    scalar_tree(e, &[])
        && a.varargs.iter().all(|v| symbol(v) || matches!(v, Value::Int(_))
            || matches!(v, Value::Tuple(items) if matches!(items.as_slice(), [x, Value::Int(_)] if symbol(x))))
        && a.varkw.iter().all(|(k, v)| k == "evaluate" && matches!(v, Value::Bool(_)))
        && !ctx.host.overrides(v, "diff")
}

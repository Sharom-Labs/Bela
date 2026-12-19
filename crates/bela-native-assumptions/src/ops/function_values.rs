//! Methods of the native `Function` (one engine object for declared,
//! built-in, formula-defined and fixed-option functions; native API design,
//! "Functions"): `Function.from_formula`, calling, `f.with_options(...)`,
//! `f.derivative(order=, at=)` and `f.domain`. C reaches them by these
//! names; the Python class is a view that calls them.
use bela_assumptions_typed::FunctionDeclaration;
use bela_core::assume::facts;
use bela_core::{Error, Expr, Node, Special};

use crate::Value;
use crate::derivative_at_point::{self, derivative_at_point};
use crate::function_value;
use crate::op::{Lit, Op, Ty, kwonly, pos, posonly, varargs, varkw};

/// Whether `v` is or holds `...` (an unnamed run in a pattern).
fn has_ellipsis(v: &Value) -> bool {
    match v {
        Value::Builtin("Ellipsis") => true,
        Value::Tuple(items) | Value::List(items) => items.iter().any(has_ellipsis),
        _ => false,
    }
}

/// A pattern argument: `...` (in tuples and lists too) is the unnamed run
/// marker.
fn pattern_argument(c: &crate::Ctx<'_>, v: &Value) -> crate::Result<Expr> {
    match v {
        Value::Builtin("Ellipsis") => Ok(bela_patterns::ellipsis(c.core)?),
        Value::Tuple(items) | Value::List(items) if items.iter().any(has_ellipsis) => {
            let items = items
                .iter()
                .map(|x| pattern_argument(c, x))
                .collect::<crate::Result<Vec<_>>>()?;
            Ok(c.core.tuple(&items)?)
        }
        _ => c.sympify_expr(v),
    }
}

/// The arguments of a call that builds a pattern (one with a run marker
/// `*u` or `...`), or None for an ordinary call.
fn pattern_arguments(c: &crate::Ctx<'_>, args: &[Value]) -> crate::Result<Option<Vec<Expr>>> {
    let pattern = args.iter().any(|v| {
        has_ellipsis(v) || matches!(v, Value::Expr(e) if bela_patterns::is_any_run(e))
    });
    if !pattern {
        return Ok(None);
    }
    args.iter()
        .map(|v| pattern_argument(c, v))
        .collect::<crate::Result<Vec<_>>>()
        .map(Some)
}

/// `f(*args)` building a pattern: an argument list holding a run marker
/// is checked only against the arities its runs could make up.
fn pattern_call(
    c: &crate::Ctx<'_>,
    f: &Value,
    args: Vec<Expr>,
    keywords: Vec<(String, Value)>,
) -> crate::Result<Value> {
    use bela_core::raw::FunctionRef;
    let runs = args.iter().filter(|a| bela_patterns::is_any_run(a)).count();
    if let Ok(FunctionRef::Head(head)) = function_value::require(c, f)
        && runs > 0
    {
        if !keywords.is_empty() {
            return Err(Error::Type(format!("{}() takes no keyword arguments", head.name())).into());
        }
        let fixed = args.len() - runs;
        if head.nargs().is_some_and(|n| !n.iter().any(|&k| k >= fixed)) {
            return Err(Error::Type(format!(
                "{} takes fewer arguments than this pattern requires",
                head.name()
            ))
            .into());
        }
        return Ok(Value::Expr(c.core.apply_(&head, args)));
    }
    function_value::call(c, f, args.into_iter().map(Value::Expr).collect(), keywords)
}

fn optional(value: Value) -> Option<Value> {
    (!value.is_none()).then_some(value)
}

pub static FROM_FORMULA: Op = Op::function(
    "native.Function.from_formula",
    "sympy_bela.ext.native.Function.from_formula",
    &[pos("formula", Ty::Callable)],
    Ty::Any,
    |c, a| {
        let f = a.value(0);
        if !c.host.is_callable(&f) {
            return Err(
                Error::Type("Function.from_formula(): formula must be callable".into()).into(),
            );
        }
        let count = c.host.parameter_count(&f)?.unwrap_or(1);
        // Fresh bound symbols, so the formula's own free symbols (even one
        // named `t`) are never captured.
        let bound = function_value::fresh_bound(c, count);
        let args = bound.iter().cloned().map(Value::Expr).collect();
        let body = bela_core::parameters::hold_evaluation(|| {
            c.sympify_expr(&c.host.call_kw_preserving(&f, args, vec![])?)
        })?;
        Ok(Value::Function(function_value::from_fresh_formula(
            c, &bound, &body, &[],
        )?))
    },
);

pub static DERIVATIVE: Op = Op::function(
    "native.Function.derivative",
    "sympy_bela.ext.native.Function.derivative",
    &[
        pos("self", Ty::Any),
        kwonly("order", Ty::Any, Lit::None),
        kwonly("at", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let f = function_value::require(c, &a.value(0))?;
        let (order, at) = (optional(a.value(1)), optional(a.value(2)));
        reject_point_count(&f, order.as_ref(), at.as_ref())?;
        let result = function_value::derivative(c, &f, order.as_ref(), at.as_ref())?;
        removable_point(c, &f, order.as_ref(), at.as_ref(), result)
    },
);

/// Argument-count checks of `f.derivative(order=, at=)`: a sequence of
/// orders of the wrong length raises `ValueError`, and `at=(0, 1)` for a
/// function of one argument raises (several values cannot be one point)
/// instead of treating the tuple as a point.
fn reject_point_count(
    f: &bela_core::raw::FunctionRef,
    order: Option<&Value>,
    at: Option<&Value>,
) -> crate::Result<()> {
    use bela_core::raw::FunctionRef;
    let count = |v: &Value| match v {
        Value::Tuple(items) | Value::List(items) => Some(items.len()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            Some(e.args().len())
        }
        _ => None,
    };
    let nargs = match f {
        FunctionRef::Builtin(b) => b.nargs(),
        FunctionRef::Head(h) => h.nargs(),
    };
    let name = f.name();
    // One order per argument: a wrong count is a ValueError, as for an
    // expression's `derivative(x, order=(1, 2))`.
    if let (Some(&[n]), Some(orders)) = (nargs, order.and_then(count))
        && orders != n
    {
        return Err(Error::InvalidArgument(format!(
            "{name}.derivative(): order= has {orders} entr{} but {name} takes {n} argument{}",
            if orders == 1 { "y" } else { "ies" },
            if n == 1 { "" } else { "s" }
        ))
        .into());
    }
    let Some(points) = at.and_then(count) else {
        return Ok(());
    };
    let arguments = match nargs {
        Some(&[n]) => n,
        Some(_) => return Ok(()),
        None => order.and_then(count).unwrap_or(1),
    };
    if arguments != 1 || points == 1 {
        return Ok(());
    }
    Err(Error::Type(format!(
        "{name}.derivative(): at= has {points} values but {name} takes 1 argument; give \
         one point, as in {name}.derivative(at=0)"
    ))
    .into())
}

/// `f.derivative(at=p)` where the derivative's formula has no value at p
/// but f does (`sinc` at 0): the derivative is the limit there when f is
/// continuous (see [`derivative_at_point`]). Functions of one argument.
fn removable_point(
    c: &crate::Ctx<'_>,
    f: &bela_core::raw::FunctionRef,
    order: Option<&Value>,
    at: Option<&Value>,
    result: Value,
) -> crate::Result<Value> {
    let (Some(at), Value::Expr(naive)) = (at, &result) else {
        return Ok(result);
    };
    if !derivative_at_point::is_undefined(naive) || !f.accepts(1) {
        return Ok(result);
    }
    let order = match order {
        None => Some(1),
        Some(Value::Int(n)) => n.to_i64(),
        Some(Value::Expr(e)) => match e.as_number() {
            Some(bela_core::Number::Integer(n)) => n.to_i64(),
            _ => None,
        },
        Some(_) => None,
    };
    let Some(order) = order
        .and_then(|k| usize::try_from(k).ok())
        .filter(|&k| k <= 16)
    else {
        return Ok(result);
    };
    let point = match at {
        Value::Tuple(items) | Value::List(items) if items.len() == 1 => &items[0],
        Value::Tuple(_) | Value::List(_) => return Ok(result),
        other => other,
    };
    let Ok(point) = c.sympify_expr(point) else {
        return Ok(result);
    };
    let x = c.core.new_dummy(Some("x"), &[]);
    let body = f.apply(c.core, std::slice::from_ref(&x))?;
    Ok(Value::Expr(derivative_at_point(
        c.core,
        &body,
        &x,
        order,
        &point,
        naive.clone(),
    )?))
}

/// The declared domain of a declared function head.
fn declared(h: &bela_core::function::FunctionHead) -> Option<Expr> {
    FunctionDeclaration::of(h).map(|d| d.domain.clone())
}

pub static DOMAIN: Op = Op::function(
    "native.Function.domain",
    "sympy_bela.ext.native.Function.domain",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let f = function_value::require(c, &a.value(0))?;
        function_value::domain(c, &f, &declared)
    },
);

pub static WITH_OPTIONS: Op = Op::function(
    "native.Function.with_options",
    "sympy_bela.ext.native.Function.with_options",
    // The receiver is positional-only, so an option or keyword named
    // `self` reaches the function (as in CPython's `(self, /, **kwargs)`).
    &[posonly("self", Ty::Any), varkw("options")],
    Ty::Any,
    |c, a| function_value::with_options(c, &a.value(0), a.varkw.clone()),
);

pub static CALL: Op = Op::function(
    "native.Function.__call__",
    "sympy_bela.ext.native.Function.__call__",
    &[
        posonly("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let f = a.value(0);
        if let Some(args) = pattern_arguments(c, &a.varargs)? {
            return pattern_call(c, &f, args, a.varkw.clone());
        }
        reject_function_arguments(c, &f, &a.varargs)?;
        let result = function_value::call(c, &f, a.varargs.clone(), a.varkw.clone())?;
        outside_domain_check(c, &f, &a.varargs, &result)?;
        Ok(result)
    },
)
// Applying a native function value is native construction (T0408).
.native_construction();

/// `sin(cos)`: a function is not a value a built-in applies to. Raise a
/// `TypeError` naming the fix (call the inner function, or compose with
/// `from_formula`) rather than failing deep inside conversion.
fn reject_function_arguments(c: &crate::Ctx<'_>, f: &Value, args: &[Value]) -> crate::Result<()> {
    if function_value::as_operation(f).is_none() {
        return Ok(());
    }
    let Some(inner) = args.iter().find(|v| function_value::is_function(v)) else {
        return Ok(());
    };
    let outer = function_value::name(c, f)?;
    let inner = function_value::name(c, inner)?;
    Err(Error::Type(format!(
        "{outer}() takes values, not the function {inner}; call it first, as in \
         {outer}({inner}(x)), or compose with \
         Function.from_formula(lambda x: {outer}({inner}(x)))"
    ))
    .into())
}

/// Calling a native function outside its domain raises `OutsideDomainError`
/// (native API design, "Functions": "Evaluating outside the domain raises
/// `OutsideDomainError`"). A call whose arguments are all finite constants
/// and whose value is complex infinity or nan (`ln(0)`, `tan(pi/2)`,
/// `(t ↦ 1/t)(0)`) is a call at a point outside the domain: the function
/// has no value there. Symbolic arguments are left alone.
fn outside_domain_check(
    c: &crate::Ctx<'_>,
    f: &Value,
    args: &[Value],
    result: &Value,
) -> crate::Result<()> {
    let Value::Expr(value) = result else {
        return Ok(());
    };
    if !matches!(
        value.node(),
        Node::Special(Special::ComplexInfinity | Special::NaN)
    ) {
        return Ok(());
    }
    let mut points = Vec::with_capacity(args.len());
    for arg in args {
        let Ok(e) = c.sympify_expr(arg) else {
            return Ok(());
        };
        if !e.is_constant() || facts(&e).finite() != Some(true) {
            return Ok(());
        }
        points.push(e.to_string());
    }
    let name = function_value::name(c, f)?;
    let message = format!(
        "{name}({}) is undefined: the point is outside the domain of {name} (see {name}.domain)",
        points.join(", ")
    );
    Err(crate::NativeError::raised(
        c,
        "sympy_bela._errors",
        "OutsideDomainError",
        vec![Value::str(&message)],
    ))
}

crate::register_ops! { FROM_FORMULA, DERIVATIVE, DOMAIN, WITH_OPTIONS, CALL }

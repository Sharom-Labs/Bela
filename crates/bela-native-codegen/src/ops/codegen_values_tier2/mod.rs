//! Approximation and rewrite values through shared arithmetic/object protocols.
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::{Error, Func, Node};
use bela_codegen::rewriting as rw;

pub static SERIESAPPROX_VALUE: Op = Op::method(
    "SeriesApprox.value",
    "sympy.codegen.approximations.SeriesApprox.value",
    "SeriesApprox",
    &[pos("self", Ty::Any), pos("fexpr", Ty::Any)],
    Ty::Any,
    seriesapprox_value,
)
.borrow_objects();
pub static SUMAPPROX_VALUE: Op = Op::method(
    "SumApprox.value",
    "sympy.codegen.approximations.SumApprox.value",
    "SumApprox",
    &[pos("self", Ty::Any), pos("add", Ty::Any)],
    Ty::Any,
    sumapprox_value,
)
.borrow_objects();
pub static FUNCMINUSONEOPTIM_REPLACE_IN_ADD: Op = Op::method(
    "FuncMinusOneOptim.replace_in_Add",
    "sympy.codegen.rewriting.FuncMinusOneOptim.replace_in_Add",
    "FuncMinusOneOptim",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    funcminusoneoptim_replace_in_add,
)
.borrow_objects();

fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(e) = value.to_expr()
    {
        match name {
            "args" => {
                return Ok(Value::Tuple(
                    e.args().iter().cloned().map(Value::Expr).collect(),
                ));
            }
            "free_symbols" => {
                return Ok(Value::Set(
                    c.core
                        .free_symbols(&e)
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                ));
            }
            "is_number" => return Ok(Value::Bool(bela_core::assume::is_number(&e))),
            _ => {}
        }
    }
    attr::get(c, value, name)
}
fn arithmetic(c: &Ctx<'_>, op: Arith, left: &Value, right: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, left, right)
}
// Python's plain-number division is inexact; symbolic Integer division is
// exact. Preserve this distinction for midpoint and sample-grid arithmetic.
fn divide(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    fn primitive(v: &Value) -> Option<f64> {
        match v {
            Value::Int(n) => Some(n.to_f64()),
            Value::Float(x) => Some(*x),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
    if let (Some(x), Some(y)) = (primitive(left), primitive(right)) {
        let floating = matches!(left, Value::Float(_)) || matches!(right, Value::Float(_));
        if y == 0.0 {
            return Err(Error::ZeroDivision(
                if floating {
                    "float division by zero"
                } else {
                    "division by zero"
                }
                .into(),
            )
            .into());
        }
        if floating {
            if (matches!(left, Value::Int(_)) && !x.is_finite())
                || (matches!(right, Value::Int(_)) && !y.is_finite())
            {
                return Err(Error::Overflow("int too large to convert to float".into()).into());
            }
            return Ok(Value::Float(x / y));
        }
        let integer = |v: &Value| match v {
            Value::Bool(b) => c.core.integer(i64::from(*b)),
            _ => c.sympify_expr(v).expect("a primitive integer"),
        };
        let quotient = c.core.div(&integer(left), &integer(right))?;
        let value = quotient.as_number().expect("an integer quotient").to_f64();
        if !value.is_finite() {
            return Err(
                Error::Overflow("integer division result too large for a float".into()).into(),
            );
        }
        return Ok(Value::Float(value));
    }
    c.host.div(c.core, left, right)
}
fn absolute(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(e) = value.to_expr() {
        return Ok(Value::Expr(c.core.func(Func::Abs, &[e])?));
    }
    match &value {
        Value::Int(n) => Ok(Value::Int(n.abs())),
        Value::Float(x) => Ok(Value::Float(x.abs())),
        Value::Bool(b) => Ok(Value::int(i64::from(*b))),
        _ => c.host.call_function("builtins", "abs", vec![value], vec![]),
    }
}
fn extremum(c: &Ctx<'_>, maximum: bool, left: Value, right: Value) -> Result<Value> {
    if c.host
        .compare(if maximum { ">" } else { "<" }, &right, &left)?
    {
        Ok(right)
    } else {
        Ok(left)
    }
}
fn bounds(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "bounds")
}
fn number(c: &Ctx<'_>, term: &Value) -> Result<bool> {
    c.host.truthy(&field(c, term, "is_number")?)
}
fn args(c: &Ctx<'_>, expr: &Value) -> Result<Vec<Value>> {
    iter::items(c, &field(c, expr, "args")?)
}
fn substitute(
    c: &Ctx<'_>,
    expr: &Value,
    method: &str,
    symbol: &Value,
    value: Value,
) -> Result<Value> {
    attr::call(
        c,
        expr,
        method,
        vec![Value::Dict(vec![(symbol.clone(), value)])],
    )
}
fn sumapprox_value(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, add) = (a.value(0), a.value(1));
    for term in args(c, &add)? {
        if number(c, &term)? || slot::contains(c, &bounds(c, &this)?, &term)? {
            continue;
        }
        let symbols = field(c, &term, "free_symbols")?;
        if c.host.len_object(&symbols)? != 1 {
            continue;
        }
        let symbol = iter::items(c, &symbols)?.remove(0);
        if !slot::contains(c, &bounds(c, &this)?, &symbol)? {
            continue;
        }
        let range = slot::get_item(c, &bounds(c, &this)?, &symbol)?;
        let range = super::fact_kb9::unpack(c, &range, 2)?;
        let interval = if c.host.exports_containers() {
            c.host.call_function(
                "sympy.codegen.approximations",
                "Interval",
                range.clone(),
                vec![],
            )?
        } else {
            Value::Expr(c.core.interval(
                &c.sympify_expr(&range[0])?,
                &c.sympify_expr(&range[1])?,
                false,
                false,
            )?)
        };
        let increasing = c.host.call_function(
            "sympy.calculus.singularities",
            "is_increasing",
            vec![term.clone(), interval.clone(), symbol.clone()],
            vec![],
        )?;
        let order = if c.host.truthy(&increasing)? {
            [0, 1]
        } else {
            let decreasing = c.host.call_function(
                "sympy.calculus.singularities",
                "is_decreasing",
                vec![term.clone(), interval, symbol.clone()],
                vec![],
            )?;
            if !c.host.truthy(&decreasing)? {
                return Ok(add);
            }
            [1, 0]
        };
        let mut endpoints = Vec::new();
        for index in order {
            let current = slot::get_item(c, &bounds(c, &this)?, &symbol)?;
            let endpoint = slot::get_item(c, &current, &Value::int(index))?;
            endpoints.push(substitute(c, &term, "subs", &symbol, endpoint)?);
        }
        slot::set_item(c, &bounds(c, &this)?, term, Value::Tuple(endpoints))?;
    }
    for term in args(c, &add)? {
        if !number(c, &term)? && !slot::contains(c, &bounds(c, &this)?, &term)? {
            return Ok(add);
        }
    }
    let terms = args(c, &add)?;
    let mut ranges = Vec::new();
    for term in &terms {
        ranges.push(if number(c, term)? {
            vec![term.clone(), term.clone()]
        } else {
            super::fact_kb9::unpack(c, &slot::get_item(c, &bounds(c, &this)?, term)?, 2)?
        });
    }
    let zero = Value::int(0);
    let mut largest = zero.clone();
    for range in &ranges {
        if c.host.compare("<=", &range[0], &zero)? && c.host.compare("<=", &zero, &range[1])? {
            continue;
        }
        let minimum = extremum(
            c,
            false,
            absolute(c, range[0].clone())?,
            absolute(c, range[1].clone())?,
        )?;
        largest = extremum(c, true, largest, minimum)?;
    }
    let mut selected = Vec::new();
    for (term, range) in args(c, &add)?.into_iter().zip(ranges) {
        let maximum = extremum(
            c,
            true,
            absolute(c, range[0].clone())?,
            absolute(c, range[1].clone())?,
        )?;
        let threshold = arithmetic(c, Arith::Mul, &largest, &attr::get(c, &this, "reltol")?)?;
        if c.host.compare(">=", &maximum, &threshold)? {
            selected.push(term);
        }
    }
    if !c.host.exports_containers()
        && let Some(expr) = add.to_expr()
        && matches!(expr.node(), Node::Add(_))
    {
        let selected = selected
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.add(selected)?));
    }
    c.host
        .call_kw_preserving(&field(c, &add, "func")?, selected, vec![])
}
fn seriesapprox_value(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, expr) = (a.value(0), a.value(1));
    let symbols = field(c, &expr, "free_symbols")?;
    if c.host.len_object(&symbols)? != 1 {
        return Ok(expr);
    }
    let symbol = iter::items(c, &symbols)?.remove(0);
    if !slot::contains(c, &bounds(c, &this)?, &symbol)? {
        return Ok(expr);
    }
    let range = super::fact_kb9::unpack(c, &slot::get_item(c, &bounds(c, &this)?, &symbol)?, 2)?;
    let midpoint = divide(
        c,
        &arithmetic(c, Arith::Add, &range[0], &range[1])?,
        &Value::int(2),
    )?;
    let top = arithmetic(
        c,
        Arith::Add,
        &attr::get(c, &this, "max_order")?,
        &Value::int(1),
    )?;
    let top = c.index(&top, "range")?;
    let mut cheapest = None;
    for n in (1..=top).rev() {
        let expansion = c.host.call_method_preserving(
            &expr,
            "series",
            vec![symbol.clone()],
            vec![("x0".into(), midpoint.clone()), ("n".into(), Value::int(n))],
        )?;
        let expansion = attr::call(c, &expansion, "removeO", vec![])?;
        let count = c.index(&attr::get(c, &this, "n_point_checks")?, "range")?;
        let mut acceptable = true;
        for index in 0..count {
            let span = arithmetic(c, Arith::Sub, &range[1], &range[0])?;
            let delta = arithmetic(c, Arith::Mul, &Value::int(index), &span)?;
            let denominator = arithmetic(
                c,
                Arith::Sub,
                &attr::get(c, &this, "n_point_checks")?,
                &Value::int(1),
            )?;
            let x = arithmetic(c, Arith::Add, &range[0], &divide(c, &delta, &denominator)?)?;
            let value = substitute(c, &expansion, "xreplace", &symbol, x.clone())?;
            let reference = substitute(c, &expr, "xreplace", &symbol, x)?;
            let ratio = divide(c, &value, &reference)?;
            let error = arithmetic(c, Arith::Sub, &Value::int(1), &ratio)?;
            let error = attr::call(c, &error, "evalf", vec![attr::get(c, &this, "_prec")?])?;
            if c.host
                .compare(">", &absolute(c, error)?, &attr::get(c, &this, "reltol")?)?
            {
                acceptable = false;
                break;
            }
        }
        if !acceptable {
            break;
        }
        cheapest = Some(expansion);
    }
    Ok(cheapest.unwrap_or(expr))
}
fn function_name(c: &Ctx<'_>, value: &Value) -> Result<String> {
    let name = match value {
        Value::Class(name) => Some(name.to_string()),
        Value::Function(bela_core::raw::FunctionRef::Builtin(function)) => {
            Some(function.name().to_string())
        }
        Value::Builtin(name) => Some((*name).to_string()),
        _ => c.host.function_class(value),
    };
    let name = match name {
        Some(name) => name,
        None => c.host.to_str(&attr::get(c, value, "__name__")?)?,
    };
    Ok(name.rsplit('.').next().unwrap_or(&name).to_string())
}
fn funcminusoneoptim_replace_in_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let function = attr::get(c, &this, "func")?;
    let name = function_name(c, &function)?;
    let function = if name == "Pow" {
        rw::FuncClass::Pow
    } else {
        rw::FuncClass::Func(
            Func::from_name(&name).ok_or_else(|| Error::Unsupported(format!("function {name}")))?,
        )
    };
    let original = a.value(1);
    let expression = c.sympify_expr(&original)?;
    let (numeric, _, _) = rw::group_add_terms(c.core, &expression, function)?;
    if numeric.is_zero() {
        return Ok(original);
    }
    let replacement = attr::get(c, &this, "func_m_1")?;
    let name = function_name(c, &replacement)?;
    let replacement =
        Func::from_name(&name).ok_or_else(|| Error::Unsupported(format!("function {name}")))?;
    let opportunistic = c.host.truthy(&attr::get(c, &this, "opportunistic")?)?;
    Ok(Value::Expr(rw::replace_in_add(
        c.core,
        &expression,
        function,
        replacement,
        opportunistic,
    )?))
}
crate::register_ops! { SERIESAPPROX_VALUE, SUMAPPROX_VALUE, FUNCMINUSONEOPTIM_REPLACE_IN_ADD, }

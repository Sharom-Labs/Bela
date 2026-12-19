//! Euler–Maclaurin summation with live caller calculus and scalar protocols.

use crate::object::{attr, base, class, compare, instance, slot, sort};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, NativeError, Result, Value, raw_ops};
use bela_core::{Compound, Error, Func, Integer, Special};

pub const HOME: &str = "sympy.concrete.summations";

pub static SUM_EULER_MACLAURIN: Op = Op::method(
    "Sum.euler_maclaurin",
    "sympy.concrete.summations.Sum.euler_maclaurin",
    "Sum",
    &[
        pos("self", Ty::Any),
        opt("m", Ty::Any, Lit::Int(0)),
        opt("n", Ty::Any, Lit::Int(0)),
        opt("eps", Ty::Any, Lit::Int(0)),
        opt("eval_integral", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    run,
)
.borrow_objects();

pub fn constant(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let s = base::global_value(c, HOME, "S", Value::Builtin("S"))?;
    if matches!(s, Value::Builtin("S")) {
        return Ok(Value::Expr(match name {
            "Zero" => c.core.integer(0),
            "Infinity" => c.core.special(Special::Infinity),
            _ => c.core.special(Special::NaN),
        }));
    }
    attr::get(c, &s, name)
}
pub fn global_function(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Builtin(name))
}
pub fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if let Value::Builtin(name) = function {
        if *name == "Dummy" {
            return Ok(Value::Expr(c.core.symbol_custom(
                Some("x"),
                &[],
                &[],
                Some(None),
            )?));
        }
        if let Some(op) = crate::find(name) {
            return c.host.call_operation(c, op, args);
        }
        if *name == "Integral" {
            let function = c.sympify_expr(&args[0])?;
            let limits = args[1..]
                .iter()
                .map(|value| c.sympify_expr(value))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.limits_new(
                Compound::Integral,
                &function,
                &limits,
                1,
            )?));
        }
        return c.call_value(&Value::Class((*name).into()), args);
    }
    base::construct(c, function, args, vec![])
}
pub fn global_call(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    invoke(c, &global_function(c, name)?, args)
}
pub fn arithmetic(c: &Ctx<'_>, op: Arith, a: Value, b: Value) -> Result<Value> {
    let a = crate::object::math_argument::math_argument(c, a)?;
    let b = crate::object::math_argument::math_argument(c, b)?;
    raw_ops::binary(c, op, &a, &b)
}
pub fn divide(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(value) = slot::binary(c, "/", &a, &b)?
    {
        return Ok(value);
    }
    c.host.div(c.core, &a, &b)
}
pub fn absolute(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let fallback = base::global_value(c, "builtins", "abs", Value::Builtin("Abs"))?;
    let function = base::global_value(c, HOME, "abs", fallback)?;
    if matches!(function, Value::Builtin("Abs")) {
        if let Some(value) = slot::unary(c, "abs", value)? {
            return Ok(value);
        }
        return Ok(Value::Expr(
            c.core.func(Func::Abs, &[c.sympify_expr(value)?])?,
        ));
    }
    base::construct(c, &function, vec![value.clone()], vec![])
}
pub fn relation(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.rich_compare(op, left, right);
    }
    if instance::of(left).is_some() || instance::of(right).is_some() {
        if op == "<" {
            return sort::rich_less(c, left, right);
        }
        let spec = |value: &Value| -> Result<_> {
            instance::of(value)
                .map(|state| instance::spec(&state))
                .transpose()
        };
        let (ls, rs) = (spec(left)?, spec(right)?);
        let reflected = matches!((ls, rs), (Some(l), Some(r)) if !std::ptr::eq(l, r) && class::mro(r).any(|base| std::ptr::eq(base, l)));
        let attempts = [(ls, "__gt__", left, right), (rs, "__lt__", right, left)];
        for index in if reflected { [1, 0] } else { [0, 1] } {
            let (spec, name, receiver, other) = attempts[index];
            if let Some(method) = spec.and_then(|spec| class::find_method(spec, name)) {
                let result = attr::invoke(c, method, receiver.clone(), vec![other.clone()])?;
                if !matches!(result, Value::NotImplemented) {
                    return Ok(result);
                }
            }
        }
        return Err(Error::Type(format!(
            "'>' not supported between instances of '{}' and '{}'",
            c.host.type_name(left),
            c.host.type_name(right)
        ))
        .into());
    }
    let kind = if op == ">" {
        Compound::StrictGreaterThan
    } else {
        Compound::StrictLessThan
    };
    Ok(Value::Expr(c.core.relational(
        kind,
        &c.sympify_expr(left)?,
        &c.sympify_expr(right)?,
    )?))
}
pub fn equal_bool(c: &Ctx<'_>, value: &Value, expected: bool) -> Result<bool> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        return Ok(*expr == c.core.boolean(expected));
    }
    c.truthy(&compare::rich_equal(c, value, &Value::Bool(expected))?)
}
pub fn substitute(c: &Ctx<'_>, f: &Value, i: &Value, at: Value) -> Result<Value> {
    attr::call(c, f, "subs", vec![i.clone(), at])
}
pub fn endpoints(
    c: &Ctx<'_>,
    f: &Value,
    i: &Value,
    a: &Value,
    b: &Value,
) -> Result<(Value, Value)> {
    let infinite = c.host.same_object(b, &constant(c, "Infinity")?);
    let fa = substitute(c, f, i, a.clone())?;
    let fb = if infinite {
        Value::int(0)
    } else {
        substitute(c, f, i, b.clone())?
    };
    Ok((fa, fb))
}
pub fn pair(a: Value, b: Value) -> Result<Value> {
    Ok(Value::Tuple(vec![a, b]))
}
pub fn small(c: &Ctx<'_>, term: &Value, eps: &Value) -> Result<Value> {
    relation(
        c,
        "<",
        &absolute(c, &attr::call(c, term, "evalf", vec![Value::int(3)])?)?,
        eps,
    )
}
pub fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let mut m = c.host.int(&args.value(1))?;
    let n = c.host.int(&args.value(2))?;
    let eps = args.value(3);
    let mut f = super::limit_reversal::field(c, &args.value(0), "function")?;
    let limits = super::limit_reversal::field(c, &args.value(0), "limits")?;
    if slot::len(c, &limits)? != 1 {
        return Err(Error::InvalidArgument("More than 1 limit".into()).into());
    }
    let limit = slot::get_item(c, &limits, &Value::int(0))?;
    let fields = super::fact_kb9::unpack(c, &limit, 3)?;
    let (i, mut a, mut b) = (fields[0].clone(), fields[1].clone(), fields[2].clone());
    if equal_bool(c, &relation(c, ">", &a, &b)?, true)? {
        if c.host.eq(
            &arithmetic(c, Arith::Sub, a.clone(), b.clone())?,
            &Value::int(1),
        )? {
            return pair(constant(c, "Zero")?, constant(c, "Zero")?);
        }
        let next_a = arithmetic(c, Arith::Add, b, Value::int(1))?;
        b = arithmetic(c, Arith::Sub, a, Value::int(1))?;
        a = next_a;
        f = raw_ops::negate(c, &f)?;
    }
    let mut sum = constant(c, "Zero")?;
    let zero = Integer::from(0);
    let one = Integer::from(1);
    if m != zero {
        if c.truthy(&attr::get(c, &b, "is_Integer")?)?
            && c.truthy(&attr::get(c, &a, "is_Integer")?)?
        {
            let count = arithmetic(
                c,
                Arith::Add,
                arithmetic(c, Arith::Sub, b.clone(), a.clone())?,
                Value::int(1),
            )?;
            m = m.min(c.host.int(&count)?);
        }
        if !c.truthy(&eps)? || c.truthy(&attr::call(c, &f, "is_polynomial", vec![i.clone()])?)? {
            let add = global_function(c, "Add")?;
            let mut terms = Vec::new();
            let mut k = zero.clone();
            while k < m {
                terms.push(substitute(
                    c,
                    &f,
                    &i,
                    arithmetic(c, Arith::Add, a.clone(), Value::Int(k.clone()))?,
                )?);
                k = k.add(&one);
            }
            sum = invoke(c, &add, terms)?;
        } else {
            let term = substitute(c, &f, &i, a.clone())?;
            if c.truthy(&term)? {
                let test = small(c, &term, &eps)?;
                if equal_bool(c, &test, true)? {
                    return pair(sum, absolute(c, &term)?);
                }
                if !equal_bool(c, &test, false)? {
                    return pair(term, constant(c, "Zero")?);
                }
            }
            sum = term;
            let mut k = one.clone();
            while k < m {
                let term = substitute(
                    c,
                    &f,
                    &i,
                    arithmetic(c, Arith::Add, a.clone(), Value::Int(k.clone()))?,
                )?;
                if c.truthy(&small(c, &term, &eps)?)? && !c.host.eq(&term, &Value::int(0))? {
                    return pair(sum, absolute(c, &term)?);
                }
                sum = arithmetic(c, Arith::Add, sum, term)?;
                k = k.add(&one);
            }
        }
        let count = arithmetic(
            c,
            Arith::Add,
            arithmetic(c, Arith::Sub, b.clone(), a.clone())?,
            Value::int(1),
        )?;
        if c.host.eq(&count, &Value::Int(m.clone()))? {
            return pair(sum, constant(c, "Zero")?);
        }
        a = arithmetic(c, Arith::Add, a, Value::Int(m))?;
    }
    let x = global_call(c, "Dummy", vec![Value::str("x")])?;
    let integral_class = global_function(c, "Integral")?;
    let integrand = substitute(c, &f, &i, x.clone())?;
    let mut integral = invoke(
        c,
        &integral_class,
        vec![integrand, Value::Tuple(vec![x, a.clone(), b.clone()])],
    )?;
    if c.truthy(&args.value(4))? {
        integral = attr::call(c, &integral, "doit", vec![])?;
    }
    sum = arithmetic(c, Arith::Add, sum, integral)?;
    let (fa, fb) = endpoints(c, &f, &i, &a, &b)?;
    let iterm = divide(c, arithmetic(c, Arith::Add, fa, fb)?, Value::int(2))?;
    let mut g = attr::call(c, &f, "diff", vec![i.clone()])?;
    let mut term = None;
    let mut k = one.clone();
    let bound = n.add(&Integer::from(2));
    while k < bound {
        let (ga, gb) = endpoints(c, &g, &i, &a, &b)?;
        let twice = Value::Int(k.mul(&Integer::from(2)));
        let coefficient = divide(
            c,
            global_call(c, "bernoulli", vec![twice.clone()])?,
            global_call(c, "factorial", vec![twice])?,
        )?;
        let value = arithmetic(
            c,
            Arith::Mul,
            coefficient,
            arithmetic(c, Arith::Sub, gb, ga)?,
        )?;
        term = Some(value.clone());
        if k > n {
            break;
        }
        if c.truthy(&eps)? && c.truthy(&value)? {
            let approximation = attr::call(c, &value, "evalf", vec![Value::int(3)])?;
            if c.host.same_object(&approximation, &constant(c, "NaN")?) {
                return pair(constant(c, "NaN")?, constant(c, "NaN")?);
            }
            if c.truthy(&relation(c, "<", &absolute(c, &approximation)?, &eps)?)? {
                break;
            }
        }
        sum = arithmetic(c, Arith::Add, sum, value)?;
        g = attr::call_kw(
            c,
            &g,
            "diff",
            vec![i.clone(), Value::int(2)],
            vec![("simplify".into(), Value::Bool(false))],
        )?;
        k = k.add(&one);
    }
    let sum = arithmetic(c, Arith::Add, sum, iterm)?;
    let term = term.ok_or_else(|| {
        NativeError::raised(
            c,
            "builtins",
            "UnboundLocalError",
            vec![Value::str(
                "cannot access local variable 'term' where it is not associated with a value",
            )],
        )
    })?;
    pair(sum, absolute(c, &term)?)
}

crate::register_ops! { SUM_EULER_MACLAURIN, }

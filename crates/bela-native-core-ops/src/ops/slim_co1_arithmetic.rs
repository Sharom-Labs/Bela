//! Associative layout and coefficient selection over the existing kernels.
use bela_core::{Context, Error, Expr, Node, Number};
use crate::object::attr;
use crate::op::{Lit, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{Op, Value};

#[inline]
pub fn no_relational(args: &[Expr], class: &str) -> bela_core::Result<()> {
    if args.iter().any(|a| matches!(a.node(), Node::Compound(k, _) if k.is_relational())) {
        Err(Error::Type(format!("Relational cannot be used in {class}")))
    } else { Ok(()) }
}

#[inline]
pub fn args_commutative<E>(values: impl Iterator<Item = std::result::Result<Option<bool>, E>>) -> std::result::Result<Option<bool>, E> {
    let mut all = true;
    for value in values {
        let Some(value) = value? else { return Ok(None); };
        all &= value;
    }
    Ok(Some(all))
}

pub fn non_expr_message(class: &str, name: impl std::fmt::Display) -> String {
    if class == "Pow" {
        format!(
            "\n    Using non-Expr arguments in Pow is deprecated (in this case, one of the\n    \
             arguments is of type {name}).\n\n    If you really did intend to construct a power \
             with this base, use the **\n    operator instead."
        )
    } else {
        format!(
            "\n\nUsing non-Expr arguments in {class} is deprecated (in this case, one of\nthe \
             arguments has type {name}).\n\nIf you really did intend to use a multiplication \
             or addition operation with\nthis object, use the * or + operator instead.\n\n"
        )
    }
}

#[inline]
pub fn raw(c: &Context, args: Vec<Expr>, mul: bool) -> bela_core::Result<Expr> {
    match args.len() {
        0 => Ok(c.integer(i64::from(mul))),
        1 => Ok(args.into_iter().next().expect("one argument")),
        _ if mul => c.mul_unevaluated(args),
        _ => c.add_unevaluated(args),
    }
}

#[inline]
pub fn coeff_mul<E, R>(c: &Context, args: Vec<Expr>, dependencies: bool, rational: bool,
    mut has: impl FnMut(&Expr) -> std::result::Result<bool, E>,
    number: impl FnOnce(&Expr) -> std::result::Result<bool, E>,
    error: impl Fn(Error) -> E,
    finish: impl FnOnce(Expr, &[Expr]) -> std::result::Result<R, E>,
) -> std::result::Result<R, E> {
    if dependencies {
        let (mut dependent, mut free) = (Vec::new(), Vec::new());
        for a in args { if has(&a)? { dependent.push(a); } else { free.push(a); } }
        let free = raw(c, free, true).map_err(error)?;
        return finish(free, &dependent);
    }
    if let Some(first) = args.first() {
        let number = matches!(first.node(), Node::Number(_)) || number(first)?;
        if number {
            let exact = matches!(first.node(), Node::Number(Number::Integer(_) | Number::Rational(_)));
            if !rational || exact { return finish(first.clone(), &args[1..]); }
            if bela_core::assume::ask(first, bela_core::assume::Fact::ExtendedNegative) == Some(true) {
                let mut rest = vec![c.neg(first).map_err(error)?];
                rest.extend_from_slice(&args[1..]);
                return finish(c.integer(-1), &rest);
            }
        }
    }
    finish(c.integer(1), &args)
}

fn coeff_mul_default(c: &crate::Ctx<'_>, x: &Expr) -> crate::Result<Value> {
    coeff_mul(c.core, bela_core::order::sympy_args(x), false, true,
        |_| Ok(false),
        |term| c.host.truthy_class_attribute(&Value::Expr(term.clone()), "is_Number"),
        crate::NativeError::from,
        |coefficient, factors| Ok(Value::Tuple(vec![Value::Expr(coefficient),
            Value::Tuple(factors.iter().cloned().map(Value::Expr).collect())])),
    )
}

pub static MUL_COEFF: Op = Op::method(
    "Mul.as_coeff_mul", "sympy.core.mul.Mul.as_coeff_mul", "Mul",
    &[pos("self", Ty::Any), varargs("deps", Ty::Any), kwonly("rational", Ty::Truthy, Lit::Bool(true)), varkw("kwargs")], Ty::Any,
    |c, a| {
        let rational = a.truthy(c, 2)?;
        let x = c.convert(&a.value(0))?;
        if rational && a.varargs.is_empty() { return coeff_mul_default(c, &x); }
        let args = bela_core::order::sympy_args(&x);
        coeff_mul(c.core, args, !a.varargs.is_empty(), rational,
            |term| c.truthy(&attr::call(c, &Value::Expr(term.clone()), "has", a.varargs.clone())?),
            |term| c.host.truthy_class_attribute(&Value::Expr(term.clone()), "is_Number"),
            crate::NativeError::from,
            |coefficient, factors| Ok(Value::Tuple(vec![Value::Expr(coefficient),
                Value::Tuple(factors.iter().cloned().map(Value::Expr).collect())])),
        )
    },
).borrow_objects().fast(crate::Fast::DefaultReceiver(coeff_mul_default));

pub static RAW: Op = Op::function(
    "_co1_raw", "sympy_bela._runtime._co1_raw",
    &[pos("args", Ty::Any), kwonly("mul", Ty::Truthy, Lit::Bool(false))], Ty::Any,
    |c, a| {
        let iterator = c.host.iterator(&a.value(0))?;
        let mut args = Vec::new();
        while let Some(v) = c.host.next_object(&iterator)? { args.push(c.convert(&v)?); }
        Ok(Value::Expr(raw(c.core, args, a.truthy(c, 1)?)?))
    },
);

pub static VALIDATE: Op = Op::function(
    "_co1_no_relational", "sympy_bela._runtime._co1_no_relational",
    &[pos("args", Ty::Any), pos("cls", Ty::Str)], Ty::Any,
    |c, a| {
        let iterator = c.host.iterator(&a.value(0))?;
        let mut args = Vec::new();
        while let Some(v) = c.host.next_object(&iterator)? { args.push(c.convert(&v)?); }
        no_relational(&args, &c.string(&a.value(1), "class")?)?;
        Ok(Value::None)
    },
);
pub static WARNING_TEXT: Op = Op::function(
    "_co1_non_expr_message", "sympy_bela._runtime._co1_non_expr_message",
    &[pos("cls", Ty::Str), pos("name", Ty::Str)], Ty::Any,
    |c, a| Ok(Value::str(&non_expr_message(&c.string(&a.value(0), "class")?, &c.string(&a.value(1), "name")?))),
);

pub static COMMUTATIVE: Op = Op::function(
    "_co1_args_commutative", "sympy_bela._runtime._co1_args_commutative", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| {
        if !c.host.exports_containers()
            && let Value::Expr(e) = a.value(0)
        {
            let values = e.args().iter().map(|term| {
                Ok::<_, crate::NativeError>(bela_core::assume::ask(
                    term, bela_core::assume::Fact::Commutative,
                ))
            });
            return Ok(args_commutative(values)?.map(Value::Bool).unwrap_or(Value::None));
        }
        let args = c.host.get_attr(&a.value(0), "args")?;
        let iterator = c.host.iterator(&args)?;
        let values = std::iter::from_fn(|| match c.host.next_object(&iterator) {
            Ok(Some(term)) => Some((|| {
                let value = c.host.get_attr(&term, "is_commutative")?;
                if value.is_none() { Ok(None) } else { Ok(Some(c.truthy(&value)?)) }
            })()),
            Ok(None) => None, Err(e) => Some(Err(e)),
        });
        Ok(args_commutative(values)?.map(Value::Bool).unwrap_or(Value::None))
    },
).borrow_objects();

pub static KEEP_COEFF: Op = Op::function(
    "_keep_coeff", "sympy.core.mul._keep_coeff",
    &[pos("coeff", Ty::Any), pos("factors", Ty::Any),
        opt("clear", Ty::Truthy, Lit::Bool(true)), opt("sign", Ty::Truthy, Lit::Bool(false))], Ty::Any,
    |c, a| {
        let clear = a.truthy(c, 2)?;
        let sign = a.truthy(c, 3)?;
        let coefficient = c.sympify_expr(&a.value(0))?;
        let factors = c.sympify_expr(&a.value(1))?;
        Ok(Value::Expr(c.core.keep_coeff_with(&coefficient, &factors, clear, sign)))
    },
);

crate::register_ops! { MUL_COEFF, RAW, VALIDATE, WARNING_TEXT, COMMUTATIVE, KEEP_COEFF }

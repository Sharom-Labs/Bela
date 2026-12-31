//! Core class-specific decomposition and numeric method shapes.
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;
use bela_core::{Expr, Node, Number, Special};

// Each shape has one kernel; descriptors retain SymPy's owner and signature.
macro_rules! shape {
    ($stat:ident, $name:literal, $home:literal, $owner:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method($name, $home, $owner, $params, Ty::Any, $kernel)
            .foreign_receiver(crate::ops::foreign_receiver::run);
    };
}

shape!(
    ADD_AS_NUMER_DENOM,
    "Add.as_numer_denom",
    "sympy.core.add.Add.as_numer_denom",
    "Add",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel
);

shape!(
    MUL_AS_NUMER_DENOM,
    "Mul.as_numer_denom",
    "sympy.core.mul.Mul.as_numer_denom",
    "Mul",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel
);

shape!(
    POW_AS_NUMER_DENOM,
    "Pow.as_numer_denom",
    "sympy.core.power.Pow.as_numer_denom",
    "Pow",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel
);

shape!(
    RATIONAL_AS_NUMER_DENOM,
    "Rational.as_numer_denom",
    "sympy.core.numbers.Rational.as_numer_denom",
    "Rational",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel
);

shape!(
    INTEGER_AS_NUMER_DENOM,
    "Integer.as_numer_denom",
    "sympy.core.numbers.Integer.as_numer_denom",
    "Integer",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel
);

shape!(
    MUL_AS_BASE_EXP,
    "Mul.as_base_exp",
    "sympy.core.mul.Mul.as_base_exp",
    "Mul",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_BASE_EXP.kernel
);

shape!(
    POW_AS_BASE_EXP,
    "Pow.as_base_exp",
    "sympy.core.power.Pow.as_base_exp",
    "Pow",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_AS_BASE_EXP.kernel
);

shape!(
    ADD_AS_REAL_IMAG,
    "Add.as_real_imag",
    "sympy.core.add.Add.as_real_imag",
    "Add",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    crate::ops::expr_methods::EXPR_AS_REAL_IMAG.kernel
);

shape!(
    MUL_AS_REAL_IMAG,
    "Mul.as_real_imag",
    "sympy.core.mul.Mul.as_real_imag",
    "Mul",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    crate::ops::expr_methods::EXPR_AS_REAL_IMAG.kernel
);

shape!(
    POW_AS_REAL_IMAG,
    "Pow.as_real_imag",
    "sympy.core.power.Pow.as_real_imag",
    "Pow",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    crate::ops::expr_methods::EXPR_AS_REAL_IMAG.kernel
);

shape!(
    SYMBOL_AS_REAL_IMAG,
    "Symbol.as_real_imag",
    "sympy.core.symbol.Symbol.as_real_imag",
    "Symbol",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    crate::ops::expr_methods::EXPR_AS_REAL_IMAG.kernel
);

shape!(
    BASIC_AS_CONTENT_PRIMITIVE,
    "Basic.as_content_primitive",
    "sympy.core.basic.Basic.as_content_primitive",
    "Basic",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    |c, a| Ok(Value::Tuple(vec![
        Value::Expr(c.core.integer(1)),
        a.value(0)
    ]))
);

shape!(
    EXPR_AS_CONTENT_PRIMITIVE,
    "Expr.as_content_primitive",
    "sympy.core.expr.Expr.as_content_primitive",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    |c, a| Ok(Value::Tuple(vec![
        Value::Expr(c.core.integer(1)),
        a.value(0)
    ]))
);

shape!(
    ADD_AS_CONTENT_PRIMITIVE,
    "Add.as_content_primitive",
    "sympy.core.add.Add.as_content_primitive",
    "Add",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    content_primitive
);

shape!(
    MUL_AS_CONTENT_PRIMITIVE,
    "Mul.as_content_primitive",
    "sympy.core.mul.Mul.as_content_primitive",
    "Mul",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    content_primitive
);

shape!(
    POW_AS_CONTENT_PRIMITIVE,
    "Pow.as_content_primitive",
    "sympy.core.power.Pow.as_content_primitive",
    "Pow",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    content_primitive
);

shape!(
    RATIONAL_AS_CONTENT_PRIMITIVE,
    "Rational.as_content_primitive",
    "sympy.core.numbers.Rational.as_content_primitive",
    "Rational",
    &[
        pos("self", Ty::Basic),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(true)),
    ],
    content_primitive
);

shape!(
    NUMBER_COULD_EXTRACT_MINUS_SIGN,
    "Number.could_extract_minus_sign",
    "sympy.core.numbers.Number.could_extract_minus_sign",
    "Number",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_COULD_EXTRACT_MINUS_SIGN.kernel
);

shape!(
    ADD_COULD_EXTRACT_MINUS_SIGN,
    "Add.could_extract_minus_sign",
    "sympy.core.add.Add.could_extract_minus_sign",
    "Add",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_COULD_EXTRACT_MINUS_SIGN.kernel
);

shape!(
    MUL_COULD_EXTRACT_MINUS_SIGN,
    "Mul.could_extract_minus_sign",
    "sympy.core.mul.Mul.could_extract_minus_sign",
    "Mul",
    &[pos("self", Ty::Basic),],
    crate::ops::expr_methods::EXPR_COULD_EXTRACT_MINUS_SIGN.kernel
);

shape!(
    RATIONAL_FLOOR,
    "Rational.floor",
    "sympy.core.numbers.Rational.floor",
    "Rational",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, false)?))
);

shape!(
    INTEGER_FLOOR,
    "Integer.floor",
    "sympy.core.numbers.Integer.floor",
    "Integer",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, false)?))
);

shape!(
    FLOAT_FLOOR,
    "Float.floor",
    "sympy.core.numbers.Float.floor",
    "Float",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, false)?))
);

shape!(
    RATIONAL_CEILING,
    "Rational.ceiling",
    "sympy.core.numbers.Rational.ceiling",
    "Rational",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, true)?))
);

shape!(
    INTEGER_CEILING,
    "Integer.ceiling",
    "sympy.core.numbers.Integer.ceiling",
    "Integer",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, true)?))
);

shape!(
    FLOAT_CEILING,
    "Float.ceiling",
    "sympy.core.numbers.Float.ceiling",
    "Float",
    &[pos("self", Ty::Basic),],
    |c, a| Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, true)?))
);

shape!(
    EXPR_AS_COEFF_ADD,
    "Expr.as_coeff_Add",
    "sympy.core.expr.Expr.as_coeff_Add",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Expr", false)
);

shape!(
    NUMBER_AS_COEFF_ADD,
    "Number.as_coeff_Add",
    "sympy.core.numbers.Number.as_coeff_Add",
    "Number",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Number", false)
);

shape!(
    RATIONAL_AS_COEFF_ADD,
    "Rational.as_coeff_Add",
    "sympy.core.numbers.Rational.as_coeff_Add",
    "Rational",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Rational", false)
);

shape!(
    ADD_AS_COEFF_ADD,
    "Add.as_coeff_Add",
    "sympy.core.add.Add.as_coeff_Add",
    "Add",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
        opt("deps", Ty::Any, Lit::None),
    ],
    |c, a| coeff_pair(c, a, "Add", false)
);

shape!(
    EXPR_AS_COEFF_MUL,
    "Expr.as_coeff_Mul",
    "sympy.core.expr.Expr.as_coeff_Mul",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Expr", true)
);

shape!(
    NUMBER_AS_COEFF_MUL,
    "Number.as_coeff_Mul",
    "sympy.core.numbers.Number.as_coeff_Mul",
    "Number",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Number", true)
);

shape!(
    RATIONAL_AS_COEFF_MUL,
    "Rational.as_coeff_Mul",
    "sympy.core.numbers.Rational.as_coeff_Mul",
    "Rational",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Rational", true)
);

shape!(
    MUL_AS_COEFF_MUL,
    "Mul.as_coeff_Mul",
    "sympy.core.mul.Mul.as_coeff_Mul",
    "Mul",
    &[
        pos("self", Ty::Basic),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
    ],
    |c, a| coeff_pair(c, a, "Mul", true)
);

shape!(
    ADD_AS_TWO_TERMS,
    "Add.as_two_terms",
    "sympy.core.add.Add.as_two_terms",
    "Add",
    &[pos("self", Ty::Basic),],
    |c, a| two_terms(c, a, false)
);

shape!(
    MUL_AS_TWO_TERMS,
    "Mul.as_two_terms",
    "sympy.core.mul.Mul.as_two_terms",
    "Mul",
    &[pos("self", Ty::Basic),],
    |c, a| two_terms(c, a, true)
);

shape!(
    ADD_PRIMITIVE,
    "Add.primitive",
    "sympy.core.add.Add.primitive",
    "Add",
    &[pos("self", Ty::Basic),],
    primitive
);

shape!(
    EXPR_COUNT_OPS,
    "Expr.count_ops",
    "sympy.core.expr.Expr.count_ops",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("visual", Ty::Truthy, Lit::Bool(false)),
    ],
    crate::ops::expr_methods::BASIC_COUNT_OPS.kernel
);

shape!(
    ADD_REMOVEO,
    "Add.removeO",
    "sympy.core.add.Add.removeO",
    "Add",
    &[pos("self", Ty::Basic),],
    crate::ops::exprs::EXPR_REMOVEO.kernel
);

shape!(
    ADD_GETO,
    "Add.getO",
    "sympy.core.add.Add.getO",
    "Add",
    &[pos("self", Ty::Basic),],
    crate::ops::exprs::EXPR_GETO.kernel
);

shape!(
    EXPR_EXTRACT_ADDITIVELY,
    "Expr.extract_additively",
    "sympy.core.expr.Expr.extract_additively",
    "Expr",
    &[pos("self", Ty::Basic), pos("c", Ty::Any),],
    extract_additively
);

shape!(
    NUMBER_AS_COEFF_MUL_TUPLE,
    "Number.as_coeff_mul",
    "sympy.core.numbers.Number.as_coeff_mul",
    "Number",
    &[
        pos("self", Ty::Basic),
        varargs("deps", Ty::Basic),
        kwonly("rational", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    number_coeff_mul
);

shape!(
    POW_INVERSE,
    "Pow.inverse",
    "sympy.core.power.Pow.inverse",
    "Pow",
    &[
        pos("self", Ty::Basic),
        opt("argindex", Ty::Any, Lit::Int(1)),
    ],
    inverse
);

fn pair(a: Expr, b: Expr) -> Value {
    Value::Tuple(vec![Value::Expr(a), Value::Expr(b)])
}

fn rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn is_number(e: &Expr) -> bool {
    e.as_number().is_some()
        // a user subclass of `Number`
        || matches!(e.node(), Node::Opaque(c, _) if c.is_number_class())
        || matches!(
            e.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            )
        )
}

/// The generic Expr stub, Number's scalar split, and the leading
/// coefficient of an Add/Mul share one shape without host callbacks.
fn coeff_pair(ctx: &Ctx<'_>, a: &Args, owner: &str, mul: bool) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let rational_only = a.truthy(ctx, 1)?;
    let c = ctx.core;
    let unit = c.integer(i64::from(mul));
    if owner == "Expr" {
        return Ok(pair(unit, e));
    }
    if matches!(owner, "Number" | "Rational") {
        return Ok(if !rational_only || owner == "Rational" {
            pair(e, unit)
        } else {
            pair(unit, e)
        });
    }
    let args = bela_core::order::sympy_args(&e);
    let Some((first, rest)) = args.split_first() else {
        return Ok(pair(unit, e));
    };
    let raw = |xs: Vec<Expr>| {
        if mul {
            c.mul_unevaluated(xs)
        } else {
            c.add_unevaluated(xs)
        }
    };
    // _new_rawargs returns the identity for no args and the sole arg
    // directly for one. Preserve the existing order for multiple args.
    let rest_of = |xs: Vec<Expr>| match xs.len() {
        0 => Ok(unit.clone()),
        1 => Ok(xs[0].clone()),
        _ => raw(xs),
    };
    if rational(first) || (!rational_only && is_number(first)) {
        return Ok(pair(first.clone(), rest_of(rest.to_vec())?));
    }
    if mul
        && rational_only
        && bela_core::assume::ask(first, bela_core::assume::Fact::ExtendedNegative) == Some(true)
        && is_number(first)
    {
        let mut xs = vec![c.neg(first)?];
        xs.extend_from_slice(rest);
        return Ok(pair(c.integer(-1), rest_of(xs)?));
    }
    Ok(pair(unit, e))
}

fn two_terms(ctx: &Ctx<'_>, a: &Args, mul: bool) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let mut args = bela_core::order::sympy_args(&e);
    if args.len() < 2 {
        return Ok(pair(ctx.core.integer(i64::from(mul)), e));
    }
    let first = args.remove(0);
    let rest = if args.len() == 1 {
        args.remove(0)
    } else if mul {
        ctx.core.mul_unevaluated(args)?
    } else {
        ctx.core.add_unevaluated(args)?
    };
    Ok(pair(first, rest))
}

pub fn content_primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let (radical, clear) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?);
    let (c, p) = ctx.detached(|| ctx.core.content_primitive(&e, radical, clear))?;
    Ok(pair(c, p))
}

fn primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    // `Add.primitive` reads `terms[0]` of the receiver's arguments: an
    // atom (C dispatches on the name) has none.
    if e.args().is_empty() {
        return Err(bela_core::Error::Index("list index out of range".into()).into());
    }
    let (c, p) = ctx.detached_value(|| ctx.core.primitive(&e))?;
    Ok(pair(ctx.core.number(c), p))
}

fn extract_additively(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let c = ctx.sympify_expr(&a.value(1))?;
    ctx.core.extract_additively_check(&e, &c)?;
    Ok(extract(ctx, &e, &c)?
        .map(Value::Expr)
        .unwrap_or(Value::None))
}

fn number_coeff_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let rational_only = a.truthy(ctx, 2)?;
    let one = ctx.core.integer(1);
    let (co, rest) = if rational(&e) || !rational_only {
        (e, vec![])
    } else if bela_core::assume::ask(&e, bela_core::assume::Fact::Negative) == Some(true) {
        (ctx.core.integer(-1), vec![Value::Expr(ctx.core.neg(&e)?)])
    } else {
        (one, vec![Value::Expr(e)])
    };
    Ok(Value::Tuple(vec![Value::Expr(co), Value::Tuple(rest)]))
}

fn inverse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    Ok(
        if matches!(e.node(), Node::Func(bela_core::Func::Exp, _))
            || matches!(e.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)))
        {
            Value::Class("log".into())
        } else {
            Value::None
        },
    )
}

/// Expr.extract_additively uses Expr.coeff's ordered noncommutative
/// matching, not the commutative-only coefficient helper used by fu.
fn extract(ctx: &Ctx<'_>, e: &Expr, c: &Expr) -> Result<Option<Expr>> {
    let core = ctx.core;
    if is_number(e) || is_number(c) || e.is_zero() || c.is_zero() || e == c {
        return Ok(core.extract_additively(e, c));
    }
    let terms = |x: &Expr| {
        if matches!(x.node(), Node::Add(_)) {
            bela_core::order::sympy_args(x)
        } else {
            vec![x.clone()]
        }
    };
    let coeff = |x: &Expr, y: &Expr| {
        crate::ops::expr_coeff::coeff(ctx, x, y, &bela_core::Integer::from(1), false, true)
    };
    let one = core.integer(1);
    let zero = core.integer(0);
    let split_add = |x: &Expr| -> Result<(Expr, Expr)> {
        if is_number(x) {
            return Ok((x.clone(), zero.clone()));
        }
        let mut ts = terms(x);
        if matches!(x.node(), Node::Add(_)) && is_number(&ts[0]) {
            let co = ts.remove(0);
            return Ok((co, core.add(ts)?));
        }
        Ok((zero.clone(), x.clone()))
    };
    let finish = |xa: Expr, diff: Expr| -> Result<Option<Expr>> {
        let rest = extract(ctx, &diff, c)?
            .filter(|x| !x.is_zero())
            .unwrap_or(diff);
        let out = core.add([xa, rest])?;
        Ok((!out.is_zero()).then_some(out))
    };
    if matches!(c.node(), Node::Add(_)) && is_number(&terms(c)[0]) {
        let co = coeff(e, c)?;
        let xa = core.mul([extract(ctx, &co, &one)?.unwrap_or(zero.clone()), c.clone()])?;
        if !xa.is_zero() {
            return finish(xa, core.sub(e, &core.mul([co, c.clone()])?)?);
        }
        let (h, t) = split_add(c)?;
        let (sh, st) = split_add(e)?;
        let (Some(a), Some(b)) = (extract(ctx, &sh, &h)?, extract(ctx, &st, &t)?) else {
            return Ok(None);
        };
        return core.add([a, b]).map(Some).map_err(Into::into);
    }
    let (mut coefficients, mut non) = (vec![], vec![]);
    for t in terms(e) {
        let co = coeff(&t, c)?;
        if co.is_zero() {
            non.push(t);
        } else {
            coefficients.push(co);
        }
    }
    let (co, diff) = (core.add(coefficients)?, core.add(non)?);
    let xa = core.mul([extract(ctx, &co, &one)?.unwrap_or(zero.clone()), c.clone()])?;
    if !xa.is_zero() {
        return finish(xa, diff);
    }
    let (mut out, mut rest) = (vec![], e.clone());
    for term in terms(c) {
        let (ac, at) = if is_number(&term) {
            (term.clone(), one.clone())
        } else if matches!(term.node(), Node::Mul(_)) {
            let mut fs = bela_core::order::sympy_args(&term);
            if is_number(&fs[0]) {
                let co = fs.remove(0);
                (co, core.mul(fs)?)
            } else {
                (one.clone(), term)
            }
        } else {
            (one.clone(), term)
        };
        let co = coeff(&rest, &at)?;
        if co.is_zero() {
            return Ok(None);
        }
        let (coc, cot) = split_add(&co)?;
        let Some(xa) = extract(ctx, &coc, &ac)? else {
            return Ok(None);
        };
        rest = core.sub(&rest, &core.mul([co, at.clone()])?)?;
        out.push(core.mul([core.add([cot, xa])?, at])?);
    }
    out.push(rest);
    core.add(out).map(Some).map_err(Into::into)
}

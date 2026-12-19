//! Round-four core method shapes; all mathematics is engine/native Rust.
use crate::Value;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use num_integer::Integer as _;
use bela_core::{Error, Integer, Number};

static REFINE: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("refine");
fn registered_refine(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    (REFINE.kernel)(c, a)
}
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_series::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

macro_rules! method {
    ($id:ident, $name:literal, $home:literal, $owner:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method($name, $home, $owner, $params, Ty::Any, $kernel)
            .foreign_receiver(crate::ops::foreign_receiver::run);
    };
}
method!(
    M0,
    "Add.matches",
    "sympy.core.add.Add.matches",
    "Add",
    &[
        pos("self", Ty::Basic),
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false))
    ],
    crate::ops::basic::MATCHES.kernel
);
method!(
    M1,
    "Mul.matches",
    "sympy.core.mul.Mul.matches",
    "Mul",
    &[
        pos("self", Ty::Basic),
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false))
    ],
    crate::ops::basic::MATCHES.kernel
);
method!(
    M2,
    "Pow.matches",
    "sympy.core.power.Pow.matches",
    "Pow",
    &[
        pos("self", Ty::Basic),
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false))
    ],
    crate::ops::basic::MATCHES.kernel
);
method!(
    M3,
    "Atom.matches",
    "sympy.core.basic.Atom.matches",
    "Atom",
    &[
        pos("self", Ty::Basic),
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false))
    ],
    crate::ops::basic::MATCHES.kernel
);
method!(
    M4,
    "Wild.matches",
    "sympy.core.symbol.Wild.matches",
    "Wild",
    &[
        pos("self", Ty::Basic),
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Any, Lit::Bool(false))
    ],
    crate::ops::basic::MATCHES.kernel
);
method!(
    M6,
    "Basic.refine",
    "sympy.core.basic.Basic.refine",
    "Basic",
    &[
        pos("self", Ty::Basic),
        opt("assumption", Ty::Any, Lit::Bool(true))
    ],
    registered_refine
);
method!(
    M9,
    "Infinity.floor",
    "sympy.core.numbers.Infinity.floor",
    "Infinity",
    &[pos("self", Ty::Basic)],
    floor
);
method!(
    M10,
    "Infinity.ceiling",
    "sympy.core.numbers.Infinity.ceiling",
    "Infinity",
    &[pos("self", Ty::Basic)],
    ceiling
);
method!(
    M11,
    "NegativeInfinity.floor",
    "sympy.core.numbers.NegativeInfinity.floor",
    "NegativeInfinity",
    &[pos("self", Ty::Basic)],
    floor
);
method!(
    M12,
    "NegativeInfinity.ceiling",
    "sympy.core.numbers.NegativeInfinity.ceiling",
    "NegativeInfinity",
    &[pos("self", Ty::Basic)],
    ceiling
);
method!(
    M13,
    "NaN.floor",
    "sympy.core.numbers.NaN.floor",
    "NaN",
    &[pos("self", Ty::Basic)],
    floor
);
method!(
    M14,
    "NaN.ceiling",
    "sympy.core.numbers.NaN.ceiling",
    "NaN",
    &[pos("self", Ty::Basic)],
    ceiling
);
method!(
    M15,
    "Number.gcd",
    "sympy.core.numbers.Number.gcd",
    "Number",
    &[pos("self", Ty::Basic), pos("other", Ty::Basic)],
    gcd
);
method!(
    M16,
    "Number.lcm",
    "sympy.core.numbers.Number.lcm",
    "Number",
    &[pos("self", Ty::Basic), pos("other", Ty::Basic)],
    lcm
);
method!(
    M17,
    "Rational.gcd",
    "sympy.core.numbers.Rational.gcd",
    "Rational",
    &[pos("self", Ty::Basic), pos("other", Ty::Basic)],
    gcd
);
method!(
    M18,
    "Rational.lcm",
    "sympy.core.numbers.Rational.lcm",
    "Rational",
    &[pos("self", Ty::Basic), pos("other", Ty::Basic)],
    lcm
);
method!(
    M19,
    "Number.cofactors",
    "sympy.core.numbers.Number.cofactors",
    "Number",
    &[pos("self", Ty::Basic), pos("other", Ty::Basic)],
    cofactors
);
method!(
    M20,
    "Number.invert",
    "sympy.core.numbers.Number.invert",
    "Number",
    &[
        pos("self", Ty::Basic),
        pos("other", Ty::Basic),
        varargs("gens", Ty::Any),
        varkw("args")
    ],
    invert
);
method!(
    M21,
    "Expr.invert",
    "sympy.core.expr.Expr.invert",
    "Expr",
    &[
        pos("self", Ty::Basic),
        pos("g", Ty::Expr),
        varargs("gens", Ty::Any),
        varkw("args")
    ],
    invert
);
method!(
    M22,
    "Rational.limit_denominator",
    "sympy.core.numbers.Rational.limit_denominator",
    "Rational",
    &[
        pos("self", Ty::Basic),
        opt("max_denominator", Ty::Any, Lit::Int(1000000))
    ],
    limit_denominator
);
method!(
    M23,
    "Expr.as_powers_dict",
    "sympy.core.expr.Expr.as_powers_dict",
    "Expr",
    &[pos("self", Ty::Basic)],
    powers
);
method!(
    M24,
    "Mul.as_powers_dict",
    "sympy.core.mul.Mul.as_powers_dict",
    "Mul",
    &[pos("self", Ty::Basic)],
    powers
);
method!(
    M25,
    "NegativeInfinity.as_powers_dict",
    "sympy.core.numbers.NegativeInfinity.as_powers_dict",
    "NegativeInfinity",
    &[pos("self", Ty::Basic)],
    powers
);
method!(
    M26,
    "Expr.as_ordered_terms",
    "sympy.core.expr.Expr.as_ordered_terms",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("order", Ty::Any, Lit::None),
        opt("data", Ty::Any, Lit::Bool(false))
    ],
    ordered_terms
);
method!(
    M27,
    "Mul.as_ordered_factors",
    "sympy.core.mul.Mul.as_ordered_factors",
    "Mul",
    &[pos("self", Ty::Basic), opt("order", Ty::Any, Lit::None)],
    ordered_factors
);
method!(
    M28,
    "Derivative.doit",
    "sympy.core.function.Derivative.doit",
    "Derivative",
    &[pos("self", Ty::Basic), varkw("hints")],
    derivative_doit
);
method!(
    M29,
    "Subs.doit",
    "sympy.core.function.Subs.doit",
    "Subs",
    &[pos("self", Ty::Basic), varkw("hints")],
    subs_doit
);
method!(
    M30,
    "UnevaluatedExpr.doit",
    "sympy.core.expr.UnevaluatedExpr.doit",
    "UnevaluatedExpr",
    &[pos("self", Ty::Basic), varkw("hints")],
    unevaluatedexpr_doit
);
method!(
    M31,
    "Derivative.as_finite_difference",
    "sympy.core.function.Derivative.as_finite_difference",
    "Derivative",
    &[
        pos("self", Ty::Basic),
        opt("points", Ty::Any, Lit::Int(1)),
        opt("x0", Ty::Any, Lit::None),
        opt("wrt", Ty::Any, Lit::None)
    ],
    finite_difference
);
pub static M32: Op = Op::function(
    "as_Basic",
    "sympy.core.basic.as_Basic",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    as_basic,
)
.identity_on_basic();
pub static M33: Op = Op::function(
    "decompose_power",
    "sympy.core.exprtools.decompose_power",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    decompose_power,
);
pub static M34: Op = Op::function(
    "decompose_power_rat",
    "sympy.core.exprtools.decompose_power_rat",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    decompose_power_rat,
);
pub static M35: Op = Op::function(
    "factor_nc",
    "sympy.core.exprtools.factor_nc",
    &[pos("expr", Ty::Expr)],
    Ty::Any,
    factor_nc,
);
pub static M36: Op = Op::function(
    "expand_2arg",
    "sympy.core.mul.expand_2arg",
    &[pos("e", Ty::Any)],
    Ty::Any,
    expand_2arg,
);

fn floor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, false)?))
}
fn ceiling(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.number_floor(&a.basic(c, 0)?, true)?))
}
fn rational_binary(c: &Ctx<'_>, a: &Args, is_lcm: bool) -> Result<Value> {
    let generic = if is_lcm {
        crate::ops::polys::LCM.kernel
    } else {
        crate::ops::polys::GCD.kernel
    };
    if a.op.receiver != Some("Rational") {
        if let Some(v) = number_binary(c, a, if is_lcm { 1 } else { 0 })? {
            return Ok(v);
        }
        return generic(c, a);
    }
    let x = a.basic(c, 0)?;
    let given = a.value(1);
    let v = if matches!(given, Value::Expr(_)) {
        given
    } else {
        let Some(v) = c.host.try_sympify(c.core, &given, true)? else {
            return Ok(Value::NotImplemented);
        };
        v
    };
    let y = c.basic(&v)?;
    if let Some((r, s)) = y.as_number().and_then(Number::as_fraction) {
        // Rational's own method, unlike Number's generic polynomial method,
        // keeps the signed numerator lcm and has this zero special case.
        if !is_lcm && y.is_zero() {
            return Ok(Value::Expr(y));
        }
        let Some((p, q)) = x.as_number().and_then(Number::as_fraction) else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'p'",
                c.host.type_name(&a.value(0))
            ))
            .into());
        };
        if is_lcm && p.is_zero() && r.is_zero() {
            return Err(Error::ZeroDivision("integer division or modulo by zero".into()).into());
        }
        return Ok(Value::Expr(if is_lcm {
            c.core.rational(signed_lcm(&p, &r), q.gcd(&s))?
        } else {
            c.core.rational(p.gcd(&r), signed_lcm(&q, &s))?
        }));
    }
    generic(c, a)
}
fn gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    rational_binary(c, a, false)
}
fn lcm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    rational_binary(c, a, true)
}
fn cofactors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(v) = number_binary(c, a, 2)? {
        return Ok(v);
    }
    (crate::ops::polys::COFACTORS.kernel)(c, a)
}
// Borrow the existing finite-number arithmetic; symbolic/domain cases
// keep using the polynomial kernel above.
fn number_binary(c: &Ctx<'_>, a: &Args, op: u8) -> Result<Option<Value>> {
    let x = a.basic(c, 0)?;
    if !matches!(a.value(1), Value::Expr(_) | Value::Int(_) | Value::Float(_)) {
        return Ok(None);
    }
    let y = a.expr(c, 1)?;
    let (Some(xn), Some(yn)) = (x.as_number(), y.as_number()) else {
        return Ok(None);
    };
    let floats = [xn, yn]
        .into_iter()
        .filter_map(|n| match n {
            Number::Float(f) => Some(f.prec()),
            _ => None,
        })
        .max();
    let g = if let Some(prec) = floats {
        c.core
            .float_mpf(bela_core::bela_mp::mpf::Mpf::one(), prec, false)
    } else {
        let (p, q) = xn.as_fraction().unwrap();
        let (r, s) = yn.as_fraction().unwrap();
        c.core.rational(p.gcd(&r), signed_lcm(&q, &s))?
    };
    Ok(Some(match op {
        0 => Value::Expr(g),
        1 => Value::Expr(if floats.is_some() {
            c.core.mul([x.clone(), y.clone()])?
        } else {
            let (p, q) = xn.as_fraction().unwrap();
            let (r, s) = yn.as_fraction().unwrap();
            c.core.rational(signed_lcm(&p, &r).abs(), q.gcd(&s))?
        }),
        _ => {
            if g.is_zero() {
                return Err(
                    Error::ZeroDivision("integer division or modulo by zero".into()).into(),
                );
            }
            Value::Tuple(vec![
                Value::Expr(g.clone()),
                Value::Expr(c.core.div(&x, &g)?),
                Value::Expr(c.core.div(&y, &g)?),
            ])
        }
    }))
}
fn invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.expr(c, 0)?;
    let y = a.expr(c, 1)?;
    if x.is_constant() && y.is_constant() {
        let mut both_integer = false;
        if let (Some((p, q)), Some((r, s))) = (
            x.as_number().and_then(Number::as_fraction),
            y.as_number().and_then(Number::as_fraction),
        ) {
            if q.is_one() && s.is_one() {
                both_integer = true;
                let (p, r) = (p.to_big(), r.to_big());
                let ex = p.extended_gcd(&r);
                if ex.gcd == num_bigint::BigInt::from(1)
                    && r != num_bigint::BigInt::from(1)
                    && r != num_bigint::BigInt::from(-1)
                {
                    return Ok(Value::Int(Integer::from_big(ex.x.mod_floor(&r))));
                }
            }
        }
        if !both_integer
            && bela_core::assume::ask(
                &c.core.sub(&y, &c.core.one())?,
                bela_core::assume::Fact::Positive,
            ) == Some(true)
        {
            return Ok(Value::Expr(c.core.div(&c.core.one(), &x)?));
        }
        return Err(
            Error::InvalidArgument(format!("inverse of {} (mod {}) does not exist", x, y)).into(),
        );
    }
    (crate::ops::polys::INVERT.kernel)(c, a)
}
fn limit_denominator(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.basic(c, 0)?;
    let max = c.host.int(&a.value(1))?.to_big();
    if max < num_bigint::BigInt::from(1) {
        return Err(Error::InvalidArgument("max_denominator should be at least 1".into()).into());
    }
    Ok(Value::Expr(
        c.core
            .rational_limit_denominator(&x, &Integer::from_big(max))?,
    ))
}
fn powers(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    if a.op.receiver == Some("NegativeInfinity") {
        // `{S.NegativeOne: 1, S.Infinity: 1}`: Python int exponents.
        let one = || Value::Int(bela_core::Integer::from(1));
        return Ok(Value::Dict(vec![
            (Value::Expr(c.core.integer(-1)), one()),
            (
                Value::Expr(c.core.special(bela_core::Special::Infinity)),
                one(),
            ),
        ]));
    }
    let items = c
        .core
        .as_powers_dict(&e)
        .into_iter()
        .map(|(x, y)| (Value::Expr(x), Value::Expr(y)))
        .collect();
    c.host.int_defaultdict(items)
}
fn ordered_terms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let ov = a.value(1);
    let order = if ov.is_none() {
        None
    } else {
        let s = c.host.to_str(&ov)?;
        let (s, rev) = s
            .strip_prefix("rev-")
            .map_or((s.as_str(), false), |s| (s, true));
        let m = bela_core::order::MonomialOrder::from_name(s).ok_or_else(|| {
            NativeError::Core(Error::InvalidArgument(format!(
                "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{s}'"
            )))
        })?;
        Some((m, rev))
    };
    let terms = bela_core::order::ordered_terms_with(&e, order);
    if !a.truthy(c, 2)?
        || (order.is_none() && bela_core::order::ordered_terms_special_case(&e).is_some())
    {
        return Ok(Value::List(terms.into_iter().map(Value::Expr).collect()));
    }
    let parts = (crate::ops::expr_methods::EXPR_AS_TERMS.kernel)(c, a)?;
    let Value::Tuple(mut pair) = parts else {
        unreachable!()
    };
    let Value::List(mut pairs) = pair.remove(0) else {
        unreachable!()
    };
    let mut out = vec![];
    for t in terms {
        if let Some(i) = pairs
            .iter()
            .position(|p| matches!(p,Value::Tuple(p) if matches!(&p[0],Value::Expr(e) if e==&t)))
        {
            out.push(pairs.remove(i));
        }
    }
    Ok(Value::Tuple(vec![Value::List(out), pair.remove(0)]))
}
fn ordered_factors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    // `self.args_cnc()`: split_1 splits a negative coefficient into -1.
    let (mut comm, nc) = c.core.args_cnc_split(&e);
    let order = a.value(1);
    if !order.is_none() {
        let s = c.host.to_str(&order)?;
        if s != "lex" && s != "grlex" && s != "grevlex" {
            return Err(Error::InvalidArgument(format!(
                "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{s}'"
            ))
            .into());
        }
    }
    let mut keys = bela_core::order::SortKeys;
    comm.sort_by_cached_key(|e| keys.key(e));
    comm.extend(nc);
    Ok(Value::List(comm.into_iter().map(Value::Expr).collect()))
}
fn deep(c: &Ctx<'_>, a: &Args) -> Result<bool> {
    for (k, v) in &a.varkw {
        if k == "deep" {
            return c.truthy(v);
        }
    }
    Ok(true)
}
fn derivative_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    Ok(Value::Expr(if deep(c, a)? {
        c.core.doit(&e)?
    } else {
        c.core.derivative_doit_shallow(&e)?
    }))
}
fn subs_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        c.core.subs_doit_deep(&a.basic(c, 0)?, deep(c, a)?)?,
    ))
}
fn unevaluatedexpr_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    // `self.args[0]`: an atom (another class's object, by name) has none.
    let args = bela_core::order::sympy_args(&e);
    let Some(arg) = args.first() else {
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    };
    Ok(Value::Expr(if deep(c, a)? {
        c.core.doit(arg)?
    } else {
        arg.clone()
    }))
}
fn finite_difference(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_series::finite_diff::Points;
    let p = a.value(1);
    let points = match c.items(&p)? {
        Some(Items::Sequence(xs)) => Points::List(
            xs.iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<_>>()?,
        ),
        _ => Points::Step(c.sympify_expr(&p)?),
    };
    let x0 = if a.value(2).is_none() {
        None
    } else {
        Some(a.expr(c, 2)?)
    };
    let wrt = if a.value(3).is_none() {
        None
    } else {
        Some(a.expr(c, 3)?)
    };
    Ok(Value::Expr(c.core.as_finite_diff(
        &a.basic(c, 0)?,
        &points,
        x0.as_ref(),
        wrt.as_ref(),
    )?))
}
fn as_basic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    fn go(c: &Ctx<'_>, v: &Value) -> Result<Value> {
        if let Value::Tuple(xs) = v {
            return Ok(Value::Expr(
                c.core.tuple(
                    &xs.iter()
                        .map(|v| go(c, v).and_then(|v| c.basic(&v)))
                        .collect::<Result<Vec<_>>>()?,
                )?,
            ));
        }
        match c.host.try_sympify(c.core, v, true)? {
            Some(v) => Ok(v),
            None => Err(Error::Type(format!(
                "Argument must be a Basic object, not `{}`",
                c.host.type_name(v)
            ))
            .into()),
        }
    }
    go(c, &a.value(0))
}
fn decompose_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (b, e) = c.core.decompose_power_pub(&a.basic(c, 0)?)?;
    Ok(Value::Tuple(vec![Value::Expr(b), Value::Int(e)]))
}
fn decompose_power_rat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (b, e) = c.core.decompose_power_rat_pub(&a.basic(c, 0)?)?;
    Ok(Value::Tuple(vec![Value::Expr(b), Value::Expr(e)]))
}
fn factor_nc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.factor_nc_pub(&a.expr(c, 0)?)?))
}
fn expand_2arg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.expand_2arg(&a.basic(c, 0)?)))
}

fn signed_lcm(a: &Integer, b: &Integer) -> Integer {
    if a.is_zero() || b.is_zero() {
        Integer::ZERO
    } else {
        a.div_mod_floor(&a.gcd(b)).0.mul(b)
    }
}

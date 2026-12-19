//! `sympy.logic.inference` (`pl_true`, `valid`, `entails`,
//! `literal_symbol`) and the `boolalg` helpers whose answers do not
//! depend on a model's order: `Boolean.equals`, `Boolean.as_set`,
//! `bool_map`, `gateinputcount`, `as_Boolean`, `anf_coeffs`.
//! Satisfiability is decided by the engine's DPLL (only its truth is
//! used here).
#[allow(unused_imports)]
use bela_logic::prelude::*;

use bela_core::{Compound as C, Error, Expr, Node, Special};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn type_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::Type(m.into()))
}

fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

/// `bool(satisfiable(e))`.
/// `satisfiable(e)` with its default algorithm (dpll2, which encodes any
/// non-Boolean subexpression as an atom).
fn satisfiable(ctx: &Ctx<'_>, e: &Expr) -> Result<bool> {
    let r = super::logic_sat::dpll2(ctx, &Value::Expr(e.clone()), false, false)?;
    Ok(!matches!(r, Value::Bool(false)))
}

/// `Not(v)`: `v` sympified (`None` stays and has no `is_Not`), a number
/// by its truth.
fn not_value(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    // `sympify(None)` is `None` in SymPy.
    let s = if v.is_none() {
        Value::None
    } else {
        ctx.sympify(v)?
    };
    if s.is_none() {
        return Err(NativeError::Core(Error::Attribute(
            "'NoneType' object has no attribute 'is_Not'".into(),
        )));
    }
    let e = ctx.basic(&s)?;
    if let Some(n) = e.as_number() {
        return Ok(ctx.core.boolean(n.is_zero()));
    }
    Ok(ctx.core.not(&e)?)
}

/// `v in (True, False)`: Python's `==` with the two bools.
fn is_bool_like(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(ctx.host.eq_bool(v, true)? || ctx.host.eq_bool(v, false)?)
}

fn truth(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        _ => None,
    }
}

/// `isinstance(e, cls)` for a native class name (a host's subclasses
/// included).
fn instance(ctx: &Ctx<'_>, e: &Expr, cls: &str) -> Result<bool> {
    Ok(ctx
        .host
        .instances(std::slice::from_ref(e), &[Value::Class(cls.into())])?[0])
}

/// SymPy's `_validate` of `pl_true`: symbols, bools and Boolean functions
/// of them.
fn valid_boolean(ctx: &Ctx<'_>, e: &Expr) -> Result<bool> {
    if matches!(e.node(), Node::Symbol(_)) || truth(e).is_some() {
        return Ok(true);
    }
    if !super::logic::is_boolean_function(ctx, e)? {
        return Ok(false);
    }
    for arg in bela_core::order::sympy_args(e) {
        if !valid_boolean(ctx, &arg)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub static PL_TRUE: Op = Op::function(
    "pl_true",
    "sympy.logic.inference.pl_true",
    &[
        pos("expr", Ty::Any),
        opt("model", Ty::Any, Lit::None),
        opt("deep", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    pl_true,
);

fn pl_true(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let given = a.value(0);
    if is_bool_like(ctx, &given)? {
        return Ok(given);
    }
    let e = ctx.sympify_expr(&given)?;
    if !valid_boolean(ctx, &e)? {
        return Err(value_error(format!(
            "{} is not a valid boolean expression",
            ctx.host.to_str(&Value::Expr(e))?
        )));
    }
    let model = a.value(1);
    let mut items = vec![];
    if ctx.truthy(&model)? {
        let kv = match &model {
            Value::Dict(kv) => kv.clone(),
            _ => match ctx.items(&model)? {
                Some(Items::Mapping(kv)) => kv,
                _ => {
                    return Err(NativeError::Core(Error::Attribute(format!(
                        "'{}' object has no attribute 'items'",
                        ctx.host.type_name(&model)
                    ))));
                }
            },
        };
        for (k, v) in kv {
            if is_bool_like(ctx, &v)? {
                // `subs` sympifies the value: `true` or `false`.
                let b = ctx.host.eq_bool(&v, true)?;
                items.push((k, Value::Expr(ctx.core.boolean(b))));
            }
        }
    }
    let r = subs(ctx, &e, items)?;
    if let Some(b) = truth(&r) {
        return Ok(Value::Bool(b));
    }
    if ctx.truthy(&a.value(2))? {
        // `pl_true(result, dict.fromkeys(result.atoms(), True))`, then
        // `valid(result)` or `not satisfiable(result)`.
        let atoms = match atoms(ctx, &r)? {
            Value::Set(xs) => xs,
            _ => vec![],
        };
        let t = Value::Expr(ctx.core.boolean(true));
        let all_true = atoms.into_iter().map(|x| (x, t.clone())).collect();
        let v = subs(ctx, &r, all_true)?;
        if truth(&v) == Some(true) {
            if !satisfiable(ctx, &ctx.core.not(&r)?)? {
                return Ok(Value::Bool(true));
            }
        } else if !satisfiable(ctx, &r)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::None)
}

/// `e.subs(model)` with SymPy's `Basic.subs`.
fn subs(ctx: &Ctx<'_>, e: &Expr, model: Vec<(Value, Value)>) -> Result<Expr> {
    if model.is_empty() {
        return Ok(e.clone());
    }
    let args = crate::bind(
        crate::ops::n11_logic_calls::subs(),
        vec![Value::Expr(e.clone()), Value::Dict(model)],
        Vec::<(&str, Value)>::new(),
    )?;
    let r = crate::ops::n11_logic_calls::subs().run(ctx, &args)?;
    ctx.sympify_expr(&r)
}

/// `e.atoms()`.
fn atoms(ctx: &Ctx<'_>, e: &Expr) -> Result<Value> {
    let args = crate::bind(
        crate::ops::n11_logic_calls::atoms(),
        vec![Value::Expr(e.clone())],
        Vec::<(&str, Value)>::new(),
    )?;
    crate::ops::n11_logic_calls::atoms().run(ctx, &args)
}

pub static VALID: Op = Op::function(
    "valid",
    "sympy.logic.inference.valid",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = not_value(ctx, &a.value(0))?;
        Ok(Value::Bool(!satisfiable(ctx, &n)?))
    },
);

pub static ENTAILS: Op = Op::function(
    "entails",
    "sympy.logic.inference.entails",
    &[pos("expr", Ty::Any), opt("formula_set", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| entails(ctx, &a.value(0), &a.value(1)),
);

/// `entails(expr, formula_set)`.
pub fn entails(ctx: &Ctx<'_>, expr: &Value, fs: &Value) -> Result<Value> {
    let mut items = vec![];
    if ctx.truthy(fs)? {
        items = match fs {
            Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => {
                xs.clone()
            }
            _ => ctx.host.iter_items(fs, false)?.ok_or_else(|| {
                type_error(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(fs)
                ))
            })?,
        };
    }
    // `And(*formula_set, Not(expr))`: the formulas strictly sympified.
    let n = not_value(ctx, expr)?;
    let strict = crate::context::SympifyOptions {
        strict: true,
        ..Default::default()
    };
    let mut items = items
        .iter()
        .map(|v| ctx.basic(&ctx.host.sympify_with(ctx.core, v, &strict)?))
        .collect::<Result<Vec<_>>>()?;
    items.push(n);
    let all = ctx.core.and_or(true, items)?;
    Ok(Value::Bool(!satisfiable(ctx, &all)?))
}

pub static LITERAL_SYMBOL: Op = Op::function(
    "literal_symbol",
    "sympy.logic.inference.literal_symbol",
    &[pos("literal", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        if matches!(v, Value::Bool(_)) {
            return Ok(v);
        }
        let Value::Expr(mut e) = v else {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'is_Symbol'",
                ctx.host.type_name(&v)
            ))));
        };
        loop {
            match e.node() {
                Node::Symbol(_) => return Ok(Value::Expr(e)),
                Node::Compound(C::Not, args) => {
                    let inner = args[0].clone();
                    e = inner;
                }
                _ => return Err(value_error("Argument must be a boolean literal.")),
            }
        }
    },
);

pub static BOOLEAN_EQUALS: Op = Op::method(
    "Boolean.equals",
    "sympy.logic.boolalg.Boolean.equals",
    "Boolean",
    &[pos("self", Ty::Basic), pos("other", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let s = ctx.basic(&a.value(0))?;
        let other = a.value(1);
        let has_rel = |e: &Expr| {
            bela_core::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|n| matches!(n.node(), Node::Compound(k, _) if k.is_relational()))
        };
        if has_rel(&s) {
            return Err(NativeError::Core(Error::NotImplemented(
                "handling of relationals".into(),
            )));
        }
        let Value::Expr(o) = &other else {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'has'",
                ctx.host.type_name(&other)
            ))));
        };
        if has_rel(o) {
            return Err(NativeError::Core(Error::NotImplemented(
                "handling of relationals".into(),
            )));
        }
        let set = |v: Value| -> Vec<Expr> {
            match v {
                Value::Set(xs) => xs.into_iter().filter_map(|x| x.to_expr()).collect(),
                _ => vec![],
            }
        };
        let (sa, oa) = (set(atoms(ctx, &s)?), set(atoms(ctx, o)?));
        if sa.len() != oa.len() || !sa.iter().all(|x| oa.contains(x)) {
            return Ok(Value::Bool(false));
        }
        let eq = ctx.core.equivalent(vec![s, o.clone()])?;
        Ok(Value::Bool(!satisfiable(ctx, &ctx.core.not(&eq)?)?))
    },
);

pub static BOOLEAN_AS_SET: Op = Op::method(
    "Boolean.as_set",
    "sympy.logic.boolalg.Boolean.as_set",
    "Boolean",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| {
        let s = ctx.basic(&a.value(0))?;
        let core = ctx.core;
        Ok(Value::Expr(ctx.detached(|| core.as_set(&s))?))
    },
);

pub static BOOL_MAP: Op = Op::function(
    "bool_map",
    "sympy.logic.boolalg.bool_map",
    &[pos("bool1", Ty::Any), pos("bool2", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        use bela_logic::boolmap::BoolMatch;
        let b1 = ctx.sympify_expr(&a.value(0))?;
        let b2 = ctx.sympify_expr(&a.value(1))?;
        let core = ctx.core;
        let (s, m) = ctx.detached(|| core.bool_map(&b1, &b2))?;
        Ok(match m {
            BoolMatch::None => Value::None,
            BoolMatch::False => Value::Bool(false),
            BoolMatch::Map(v) if v.is_empty() => Value::Dict(vec![]),
            BoolMatch::Map(v) => Value::Tuple(vec![
                Value::Expr(s),
                Value::Dict(
                    v.into_iter()
                        .map(|(x, y)| (Value::Expr(x), Value::Expr(y)))
                        .collect(),
                ),
            ]),
        })
    },
);

pub static GATEINPUTCOUNT: Op = Op::function(
    "gateinputcount",
    "sympy.logic.boolalg.gateinputcount",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        let e = match &v {
            Value::Expr(e) if instance(ctx, e, "Boolean")? => e.clone(),
            _ => return Err(type_error("Expression must be Boolean")),
        };
        Ok(Value::int(gates(ctx, &e)?))
    },
);

/// The gate inputs of `e` (`BooleanGates`: `And`, `Or`, `Xor`, `Nand`,
/// `Nor`, `Not`, `Xnor`, `ITE`).
fn gates(ctx: &Ctx<'_>, e: &Expr) -> Result<i64> {
    if !matches!(
        e.node(),
        Node::Compound(
            C::And | C::Or | C::Xor | C::Nand | C::Nor | C::Not | C::Xnor | C::ITE,
            _
        )
    ) {
        return Ok(0);
    }
    let args = bela_core::order::sympy_args(e);
    let mut n = args.len() as i64;
    for x in &args {
        if !instance(ctx, x, "Boolean")? {
            return Err(type_error("Expression must be Boolean"));
        }
        n += gates(ctx, x)?;
    }
    Ok(n)
}

pub static AS_BOOLEAN: Op = Op::function(
    "as_Boolean",
    "sympy.logic.boolalg.as_Boolean",
    &[pos("e", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        if ctx.host.eq_bool(&v, true)? {
            return Ok(Value::Expr(ctx.core.boolean(true)));
        }
        if ctx.host.eq_bool(&v, false)? {
            return Ok(Value::Expr(ctx.core.boolean(false)));
        }
        if let Value::Expr(e) = &v {
            if matches!(e.node(), Node::Symbol(_)) {
                return Ok(
                    match bela_core::assume::ask(e, bela_core::assume::Fact::Zero) {
                        None => v.clone(),
                        Some(z) => Value::Expr(ctx.core.boolean(!z)),
                    },
                );
            }
            if instance(ctx, e, "Boolean")? {
                return Ok(v.clone());
            }
        }
        Err(type_error(format!(
            "expecting bool or Boolean, not `{}`.",
            ctx.host.to_str(&v)?
        )))
    },
);

pub static ANF_COEFFS: Op = Op::function(
    "anf_coeffs",
    "sympy.logic.boolalg.anf_coeffs",
    &[pos("truthvalues", Ty::Any)],
    Ty::Any,
    |ctx, a| Ok(Value::List(anf_coeffs(ctx, &a.value(0))?)),
);

/// `anf_coeffs(truthvalues)`, over Python's `^` of the given values.
pub fn anf_coeffs(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let tv = match v {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        _ => ctx.host.iter_items(v, true)?.ok_or_else(|| {
            type_error(format!(
                "object of type '{}' has no len()",
                ctx.host.type_name(v)
            ))
        })?,
    };
    let len = tv.len();
    let n = usize::BITS - len.leading_zeros();
    let n = n.saturating_sub(1) as usize;
    if len != 1 << n {
        return Err(value_error(format!(
            "The number of truth values must be a power of two, got {len}"
        )));
    }
    // `x ^ y` over Python's ints and bools (a bool only from two bools).
    let xor = |x: &Value, y: &Value| -> Result<Value> {
        match (x, y) {
            (Value::Bool(p), Value::Bool(q)) => Ok(Value::Bool(p ^ q)),
            _ => {
                let int = |v: &Value| -> Option<num_bigint::BigInt> {
                    match v {
                        Value::Bool(b) => Some(num_bigint::BigInt::from(u8::from(*b))),
                        Value::Int(i) => Some(i.to_big()),
                        _ => None,
                    }
                };
                match (int(x), int(y)) {
                    (Some(p), Some(q)) => Ok(Value::Int(bela_core::Integer::from_big(p ^ q))),
                    _ => Err(type_error(format!(
                        "unsupported operand type(s) for ^: '{}' and '{}'",
                        ctx.host.type_name(x),
                        ctx.host.type_name(y)
                    ))),
                }
            }
        }
    };
    let mut coeffs: Vec<Vec<Value>> = tv.into_iter().map(|v| vec![v]).collect();
    for i in 0..n {
        let mut tmp = vec![];
        for j in 0..(1usize << (n - i - 1)) {
            let (l, r) = (&coeffs[2 * j], &coeffs[2 * j + 1]);
            let mut row = l.clone();
            for (x, y) in l.iter().zip(r) {
                row.push(xor(x, y)?);
            }
            tmp.push(row);
        }
        coeffs = tmp;
    }
    Ok(coeffs.swap_remove(0))
}

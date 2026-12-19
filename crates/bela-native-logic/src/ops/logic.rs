//! `sympy.logic.boolalg`'s normal forms, their tests and
//! `simplify_logic`, `SOPform`/`POSform` and the algebraic normal form,
//! over `bela_logic::boolalg`; `BooleanFunction.simplify`.
use bela_logic::prelude::BoolalgAnfContext as _;
use bela_logic::prelude::BoolalgContext as _;
#[allow(unused_imports)]
use bela_logic::prelude::*;

use bela_core::{Error, Expr};
use bela_logic::boolalg::qm::QmTerm;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

/// `isinstance(e, BooleanFunction)` (a host class's instances included).
pub fn is_boolean_function(ctx: &Ctx<'_>, e: &Expr) -> Result<bool> {
    use bela_core::{Compound as C, Node};
    if matches!(
        e.node(),
        Node::Compound(
            C::And
                | C::Or
                | C::Not
                | C::Xor
                | C::Implies
                | C::Equivalent
                | C::Nand
                | C::Nor
                | C::Xnor
                | C::ITE,
            _
        )
    ) {
        return Ok(true);
    }
    // A host class (a user `BooleanFunction` subclass).
    if !matches!(e.node(), Node::Opaque(..)) {
        return Ok(false);
    }
    Ok(ctx.host.instances(
        std::slice::from_ref(e),
        &[Value::Class("BooleanFunction".into())],
    )?[0])
}

macro_rules! unary {
    ($($stat:ident $name:literal => $f:expr;)*) => {$(
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.logic.boolalg.", $name),
            &[pos("expr", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let e = ctx.sympify_expr(&a.value(0))?;
                #[allow(clippy::redundant_closure_call)]
                ($f)(ctx, e)
            },
        );
    )*};
}

unary! {
    IS_CNF "is_cnf" => |_: &Ctx<'_>, e: Expr| Ok(Value::Bool(bela_core::boolean_support::is_cnf(&e)));
    IS_DNF "is_dnf" => |_: &Ctx<'_>, e: Expr| Ok(Value::Bool(bela_logic::boolalg::is_dnf(&e)));
    IS_ANF "is_anf" => |_: &Ctx<'_>, e: Expr| Ok(Value::Bool(bela_logic::boolalg::anf::is_anf(&e)));
}

/// `is_literal(expr)` (not sympified: `expr in (True, False)` or
/// `expr.is_Atom` of a Python object).
pub static IS_LITERAL: Op = Op::function(
    "is_literal",
    "sympy.logic.boolalg.is_literal",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        if let Value::Expr(e) = &v {
            return Ok(Value::Bool(bela_core::boolean_support::is_literal(e)));
        }
        let unit = match &v {
            Value::Bool(_) => true,
            Value::Int(i) => i.to_i64().is_some_and(|i| i == 0 || i == 1),
            Value::Float(x) => *x == 0.0 || *x == 1.0,
            _ => false,
        };
        if unit {
            return Ok(Value::Bool(true));
        }
        Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'is_Atom'",
            ctx.host.type_name(&v)
        ))))
    },
);

/// `_distribute((expr, f, g))`: an expression of the outer class is
/// distributed, anything else (not sympified) returned as is.
macro_rules! distribute {
    ($($stat:ident $name:literal => $method:ident;)*) => {$(
        pub static $stat: Op = Op::function(
            $name,
            concat!("sympy.logic.boolalg.", $name),
            &[pos("expr", Ty::Any)],
            Ty::Any,
            |ctx, a| match a.value(0) {
                Value::Expr(e) => Ok(Value::Expr(ctx.core.$method(&e)?)),
                v => Ok(v),
            },
        );
    )*};
}

distribute! {
    DISTRIBUTE_AND_OVER_OR "distribute_and_over_or" => distribute_and_over_or;
    DISTRIBUTE_OR_OVER_AND "distribute_or_over_and" => distribute_or_over_and;
    DISTRIBUTE_XOR_OVER_AND "distribute_xor_over_and" => distribute_xor_over_and;
}

/// `to_nnf(expr, simplify)`: `expr` as given if already in negation normal
/// form, else `expr.to_nnf(simplify)`.
fn nnf(ctx: &Ctx<'_>, given: Value, simplify: bool) -> Result<Value> {
    let e = ctx.sympify_expr(&given)?;
    if bela_logic::boolalg::is_nnf(ctx.core, &e, simplify)? {
        return Ok(given);
    }
    Ok(Value::Expr(ctx.core.to_nnf_opt(&e, simplify)?))
}

pub static ELIMINATE_IMPLICATIONS: Op = Op::function(
    "eliminate_implications",
    "sympy.logic.boolalg.eliminate_implications",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| nnf(ctx, a.value(0), false),
);

pub static IS_NNF: Op = Op::function(
    "is_nnf",
    "sympy.logic.boolalg.is_nnf",
    &[
        pos("expr", Ty::Any),
        opt("simplified", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a| {
        let e = ctx.sympify_expr(&a.value(0))?;
        let s = ctx.truthy(&a.value(1))?;
        Ok(Value::Bool(bela_logic::boolalg::is_nnf(ctx.core, &e, s)?))
    },
);

pub static TO_NNF: Op = Op::function(
    "to_nnf",
    "sympy.logic.boolalg.to_nnf",
    &[
        pos("expr", Ty::Any),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a| {
        let s = ctx.truthy(&a.value(1))?;
        nnf(ctx, a.value(0), s)
    },
);

pub static TO_ANF: Op = Op::function(
    "to_anf",
    "sympy.logic.boolalg.to_anf",
    &[pos("expr", Ty::Any), opt("deep", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    |ctx, a| {
        let e = ctx.sympify_expr(&a.value(0))?;
        let deep = ctx.truthy(&a.value(1))?;
        Ok(Value::Expr(ctx.core.to_anf(&e, deep)?))
    },
);

/// `to_cnf(v)` with its defaults (`simplify=False`, `force=False`).
pub fn to_cnf_value(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    let v = ctx.sympify(v)?;
    Ok(match &v {
        Value::Expr(e) if is_boolean_function(ctx, e)? => {
            Value::Expr(ctx.core.to_cnf(e, false, false)?)
        }
        _ => v,
    })
}

fn cnf_dnf(ctx: &Ctx<'_>, a: &Args, cnf: bool) -> Result<Value> {
    // `expr = sympify(expr)` (None and containers stay what `sympify`
    // makes of them), returned unless a `BooleanFunction`.
    let v = ctx.sympify(&a.value(0))?;
    let simplify = ctx.truthy(&a.value(1))?;
    let force = ctx.truthy(&a.value(2))?;
    let e = match &v {
        Value::Expr(e) if is_boolean_function(ctx, e)? => e.clone(),
        _ => return Ok(v),
    };
    Ok(Value::Expr(if cnf {
        ctx.core.to_cnf(&e, simplify, force)?
    } else {
        ctx.core.to_dnf(&e, simplify, force)?
    }))
}

const FORM_PARAMS: &[crate::op::Param] = &[
    pos("expr", Ty::Any),
    opt("simplify", Ty::Any, Lit::Bool(false)),
    opt("force", Ty::Any, Lit::Bool(false)),
];

pub static TO_CNF: Op = Op::function(
    "to_cnf",
    "sympy.logic.boolalg.to_cnf",
    FORM_PARAMS,
    Ty::Any,
    |ctx, a| cnf_dnf(ctx, a, true),
);

pub static TO_DNF: Op = Op::function(
    "to_dnf",
    "sympy.logic.boolalg.to_dnf",
    FORM_PARAMS,
    Ty::Any,
    |ctx, a| cnf_dnf(ctx, a, false),
);

pub static SIMPLIFY_LOGIC: Op = Op::function(
    "simplify_logic",
    "sympy.logic.boolalg.simplify_logic",
    &[
        pos("expr", Ty::Any),
        opt("form", Ty::Str, Lit::None),
        opt("deep", Ty::Any, Lit::Bool(true)),
        opt("force", Ty::Any, Lit::Bool(false)),
        opt("dontcare", Ty::Any, Lit::None),
    ],
    Ty::Any,
    simplify_logic,
);

fn simplify_logic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `form not in (None, 'cnf', 'dnf')`
    let form = a.value(1);
    let form = match ctx.string_value(&form).as_deref() {
        _ if form.is_none() => None,
        Some("cnf") => Some(true),
        Some("dnf") => Some(false),
        _ => {
            return Err(NativeError::Core(Error::InvalidArgument(
                "form can be cnf or dnf only".into(),
            )));
        }
    };
    let e = ctx.sympify_expr(&a.value(0))?;
    let deep = ctx.truthy(&a.value(2))?;
    let force = ctx.truthy(&a.value(3))?;
    let dc = match a.value(4) {
        Value::None => None,
        v => Some(ctx.sympify_expr(&v)?),
    };
    let core = ctx.core;
    let r = ctx.detached(|| core.simplify_logic(&e, form, deep, force, dc.as_ref()))?;
    Ok(Value::Expr(r))
}

/// The items of an iterable (a mapping's keys).
fn iterable(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    use crate::context::Items;
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        v => match ctx.items(v)? {
            Some(Items::Sequence(xs) | Items::Set(xs)) => Ok(xs),
            Some(Items::Mapping(kv)) => Ok(kv.into_iter().map(|(k, _)| k).collect()),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))),
        },
    }
}

/// `_input_to_binlist`'s terms: ints, dicts of the variables' values, or
/// lists of bits.
fn terms(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<QmTerm>> {
    let items = iterable(ctx, v)?;
    let mut out = Vec::with_capacity(items.len());
    let bit = |b: &Value| -> Result<i64> { ctx.index(b, "bit") };
    for val in items {
        match &val {
            Value::Int(i) => out.push(QmTerm::Int(i.clone())),
            Value::Bool(b) => out.push(QmTerm::Int(bela_core::Integer::Small(i64::from(*b)))),
            Value::List(xs) | Value::Tuple(xs) => {
                out.push(QmTerm::Bits(xs.iter().map(bit).collect::<Result<_>>()?))
            }
            Value::Dict(_) | Value::Foreign(_) => match ctx.items(&val)? {
                Some(crate::context::Items::Mapping(kv)) => out.push(QmTerm::Dict(
                    kv.iter()
                        .map(|(k, b)| Ok((ctx.sympify_expr(k)?, bit(b)?)))
                        .collect::<Result<_>>()?,
                )),
                _ => return Err(term_error()),
            },
            _ => return Err(term_error()),
        }
    }
    Ok(out)
}

fn term_error() -> NativeError {
    NativeError::Core(Error::Type(
        "A term list can only contain lists, ints or dicts.".into(),
    ))
}

fn qm_form(ctx: &Ctx<'_>, a: &Args, sop: bool) -> Result<Value> {
    let (vars, minterms, dontcares) = (a.value(0), a.value(1), a.value(2));
    if !ctx.truthy(&minterms)? {
        return Ok(Value::Expr(ctx.core.boolean(false)));
    }
    let vs = iterable(ctx, &vars)?
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let minterms = terms(ctx, &minterms)?;
    let dontcares = if ctx.truthy(&dontcares)? {
        terms(ctx, &dontcares)?
    } else {
        vec![]
    };
    Ok(Value::Expr(
        ctx.core.qm_form(&vs, &minterms, &dontcares, sop)?,
    ))
}

const QM_PARAMS: &[crate::op::Param] = &[
    pos("variables", Ty::Any),
    pos("minterms", Ty::Any),
    opt("dontcares", Ty::Any, Lit::None),
];

pub static SOPFORM: Op = Op::function(
    "SOPform",
    "sympy.logic.boolalg.SOPform",
    QM_PARAMS,
    Ty::Any,
    |ctx, a| qm_form(ctx, a, true),
);

pub static POSFORM: Op = Op::function(
    "POSform",
    "sympy.logic.boolalg.POSform",
    QM_PARAMS,
    Ty::Any,
    |ctx, a| qm_form(ctx, a, false),
);

pub static BOOLEANFUNCTION_SIMPLIFY: Op = Op::method(
    "BooleanFunction.simplify",
    "sympy.logic.boolalg.BooleanFunction.simplify",
    "BooleanFunction",
    &[pos("self", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |ctx, a| {
        let op = crate::ops::n11_logic_calls::simplify();
        let mut positional = vec![a.value(0)];
        positional.extend(a.varargs.iter().cloned());
        op.run(ctx, &crate::bind(op, positional, a.varkw.clone())?)
    },
);

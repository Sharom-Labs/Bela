//! Native-only condition positions. Validate the value before conversion:
//! symbolic true/false are expressions; a host bool has already lost its
//! originating comparison and must not be turned into an expression here.
use bela_assumptions_checked::native_conditions as engine;
use bela_core::{Compound, Error, Expr, Func, Node};

use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::{Ctx, Result, Value};

/// Read a native condition without ever coercing a host literal's truth.
pub fn condition(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Value::Expr(e) = value {
        engine::require_condition(c.core, e)?;
        return Ok(e.clone());
    }
    let message = if matches!(value, Value::Bool(_)) {
        "a Python bool is not a symbolic condition; use a.equal_to(b) or a.not_equal_to(b) instead of == or !="
    } else {
        "expected a symbolic condition; use a.equal_to(b) or a.not_equal_to(b) for symbolic equality"
    };
    Err(Error::Type(message.into()).into())
}

fn conditions(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Expr>> {
    values.iter().map(|v| condition(c, v)).collect()
}

const RELATION_PARAMS: &[crate::op::Param] = &[pos("a", Ty::Basic), pos("b", Ty::Basic)];

fn relation(c: &Ctx<'_>, a: &crate::Args, kind: Compound) -> Result<Value> {
    let lhs = a.expr(c, 0)?;
    let rhs = a.expr(c, 1)?;
    Ok(Value::Expr(c.core.relational(kind, &lhs, &rhs)?))
}

pub static EQUAL: Op = Op::function(
    "native.Equal",
    "sympy_bela.ext.native.Equal",
    RELATION_PARAMS,
    Ty::Basic,
    |c, a| relation(c, a, Compound::Equality),
);

pub static NOT_EQUAL: Op = Op::function(
    "native.NotEqual",
    "sympy_bela.ext.native.NotEqual",
    RELATION_PARAMS,
    Ty::Basic,
    |c, a| relation(c, a, Compound::Unequality),
);

pub static PIECEWISE: Op = Op::function(
    "native.Piecewise",
    "sympy_bela.ext.native.Piecewise",
    &[
        varargs("branches", Ty::Any),
        kwonly("otherwise", Ty::Basic, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let mut pairs = Vec::with_capacity(a.varargs.len() + 1);
        for branch in &a.varargs {
            let (value, guard) = if let Value::Expr(e) = branch
                && matches!(e.node(), Node::Compound(Compound::Tuple, _))
                && let [value, guard] = e.args()
            {
                (Value::Expr(value.clone()), Value::Expr(guard.clone()))
            } else {
                let malformed = || Error::Type("Piecewise expects (value, condition) pairs".into());
                // Use typed items, not the identity-preserving tuple codec:
                // a Python bool nested in the tuple must stay a Value::Bool.
                if !c.host.is_tuple(branch)? {
                    return Err(malformed().into());
                }
                let Some(crate::Items::Sequence(pair)) = c.items(branch)? else {
                    return Err(malformed().into());
                };
                let [value, guard] = <[Value; 2]>::try_from(pair).map_err(|_| malformed())?;
                (value, guard)
            };
            let guard = condition(c, &guard)?;
            pairs.push(c.core.expr_cond_pair_new(&c.convert(&value)?, &guard)?);
        }
        if a.given(1).is_some() {
            pairs.push(
                c.core
                    .expr_cond_pair_new(&a.expr(c, 1)?, &c.core.boolean(true))?,
            );
        }
        if pairs.is_empty() {
            return Err(Error::Type("Piecewise requires a branch or otherwise=".into()).into());
        }
        Ok(Value::Expr(c.core.func(Func::Piecewise, &pairs)?))
    },
);

pub static CONDITION_SET: Op = Op::function(
    "native.ConditionSet",
    "sympy_bela.ext.native.ConditionSet",
    &[
        pos("symbol", Ty::Basic),
        pos("condition", Ty::Any),
        opt("base_set", Ty::Basic, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let guard = condition(c, &a.value(1))?;
        let base = a
            .opt_expr(c, 2)?
            .unwrap_or_else(|| c.core.set_singleton(Compound::UniversalSet));
        Ok(Value::Expr(c.core.set_rebuild(
            Compound::ConditionSet,
            vec![a.expr(c, 0)?, guard, base],
        )?))
    },
);

pub static ASK: Op = Op::function(
    "native.ask",
    "sympy_bela.ext.native.ask",
    &[
        varargs("conditions", Ty::Any),
        kwonly("unknown", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let ps = conditions(c, &a.varargs)?;
        let fallback = match a.value(1) {
            v @ (Value::None | Value::Bool(_)) => v,
            _ => return Err(Error::Type("unknown must be a bool".into()).into()),
        };
        Ok(match engine::ask_all(c.core, &ps)? {
            Some(answer) => Value::Bool(answer),
            None if fallback.is_none() => {
                let question = ps
                    .iter()
                    .map(bela_core::display::to_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                crate::unknown::value(question, Some("pass unknown=False for a fallback"))
            }
            None => fallback,
        })
    },
);

pub static REFINE: Op = Op::function(
    "native.refine",
    "sympy_bela.ext.native.refine",
    &[pos("expr", Ty::Basic), varargs("conditions", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let ps = conditions(c, &a.varargs)?;
        Ok(Value::Expr(engine::refine(c.core, &a.expr(c, 0)?, &ps)?))
    },
);

pub static ASSUMING: Op = Op::function(
    "native.assuming",
    "sympy_bela.ext.native.assuming",
    &[varargs("conditions", Ty::Any)],
    Ty::Int,
    |c, a| {
        Ok(Value::int(engine::enter(
            c.core,
            &conditions(c, &a.varargs)?,
        )?))
    },
);

pub static END_ASSUMING: Op = Op::function(
    "native._end_assuming",
    "sympy_bela.ext.native._end_assuming",
    &[pos("scope", Ty::Int)],
    Ty::Any,
    |c, a| {
        engine::leave(c.core, a.int(c, 0)?)?;
        Ok(Value::None)
    },
);

crate::register_ops! { EQUAL, NOT_EQUAL, PIECEWISE, CONDITION_SET, ASK, REFINE, ASSUMING, END_ASSUMING, CANCEL, WITHOUT_HOLES, DEFINED_WHEN }

pub static CANCEL: Op = Op::function(
    "native.cancel",
    "sympy_bela.Expression.cancel",
    &[pos("expr", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        use bela_assumptions_checked::native_holes as holes;
        let value = a.expr(c, 0)?;
        let (body, inherited) = holes::branch(&value)
            .map_or((&value, None), |(body, guard)| (body, Some(guard.clone())));
        let (reduced, poles) = c.detached(|| bela_polytools::poly::holes::cancel(c.core, body))?;
        Ok(Value::Expr(holes::exclude_poles(
            c.core, reduced, poles, inherited,
        )?))
    },
);

pub static WITHOUT_HOLES: Op = Op::method(
    "Expr.without_holes",
    "sympy_bela.ext.native.Expr.without_holes",
    "Expr",
    &[pos("self", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            bela_assumptions_checked::native_holes::without_holes(c.core, &a.expr(c, 0)?)?,
        ))
    },
);

pub static DEFINED_WHEN: Op = Op::function(
    "native.defined_when",
    "sympy_bela.ext.native.defined_when",
    &[pos("expr", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            bela_assumptions_checked::native_holes::defined_when(c.core, &a.expr(c, 0)?)?,
        ))
    },
);

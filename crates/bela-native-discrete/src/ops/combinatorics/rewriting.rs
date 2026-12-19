//! Confluence of shared rewriting systems, without interpreter mathematics.
use crate::op::{Lit, Ty, opt, pos};
use crate::{
    Args, Ctx, Op, Result, Value,
    rewriting::{self, State},
};
use bela_combinatorics::{free_groups::Word, rewriting::RewritingSystem};
use bela_core::Error;
fn state(ctx: &Ctx<'_>, value: &Value) -> Result<State> {
    ctx.host
        .shared_object(value)?
        .and_then(|o| o.typed::<RewritingSystem>())
        .ok_or_else(|| Error::Type("expected rewriting system".into()).into())
}
fn make(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let state = state(ctx, &a.value(0))?;
    let check = ctx.truthy(&a.value(1))?;
    let result = {
        let mut rs = state
            .lock()
            .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?;
        rs.make_confluent(check)
    };
    Ok(result
        .map_err(rewriting::error)?
        .map(Value::Bool)
        .unwrap_or(Value::None))
}
fn check(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if ctx.host.overrides(&a.value(0), "make_confluent") {
        let method = ctx.host.get_method(&a.value(0), "make_confluent")?;
        return ctx
            .host
            .call_kw(&method, vec![], vec![("check".into(), Value::Bool(true))]);
    }
    let state = state(ctx, &a.value(0))?;
    let result = {
        let mut rs = state
            .lock()
            .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?;
        rs.check_confluence()
    };
    Ok(Value::Bool(result.map_err(rewriting::error)?))
}
pub static REWRITE_MAKE: Op = Op::method(
    "RewritingSystem.make_confluent",
    "sympy.combinatorics.rewritingsystem.RewritingSystem.make_confluent",
    "RewritingSystem",
    &[
        pos("self", Ty::Any),
        opt("check", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    make,
);
pub static REWRITE_CHECK: Op = Op::method(
    "RewritingSystem._check_confluence",
    "sympy.combinatorics.rewritingsystem.RewritingSystem._check_confluence",
    "RewritingSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    check,
);
pub static REWRITE_NEW: Op = Op::function(
    "_rewriting_new",
    "sympy_bela._runtime.rewriting_new",
    &[pos("rank", Ty::Any), pos("relators", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let rank = usize::try_from(a.int(ctx, 0)?)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
        let relators = crate::coset::words(&a.value(1))?;
        Ok(Value::Shared(rewriting::new(rank, &relators)?.object()))
    },
);
fn word(w: &Word) -> Value {
    Value::Tuple(
        w.0.iter()
            .map(|&(g, e)| Value::Tuple(vec![Value::int(g as i64), Value::int(e)]))
            .collect(),
    )
}
pub static REWRITE_RULES: Op = Op::function(
    "_rewriting_rules",
    "sympy_bela._runtime.rewriting_rules",
    &[pos("object", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let state = state(ctx, &a.value(0))?;
        let rules = {
            state
                .lock()
                .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?
                .rules
                .clone()
        };
        Ok(Value::List(
            rules
                .0
                .iter()
                .map(|(k, v)| Value::Tuple(vec![word(k), word(v)]))
                .collect(),
        ))
    },
);
pub static REWRITE_LIMIT: Op = Op::function(
    "_rewriting_limit",
    "sympy_bela._runtime.rewriting_limit",
    &[pos("object", Ty::Any), opt("limit", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let state = state(ctx, &a.value(0))?;
        let limit =
            if a.value(1).is_none() {
                None
            } else {
                Some(usize::try_from(a.int(ctx, 1)?).map_err(|_| {
                    Error::Overflow("can't convert negative int to unsigned".into())
                })?)
            };
        let mut rs = state
            .lock()
            .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?;
        if let Some(limit) = limit {
            rs.set_max(limit);
        }
        Ok(Value::Int(bela_core::Integer::from(
            num_bigint::BigInt::from(rs.maxeqns),
        )))
    },
);
// Typed rule-map field writes: do not run completion or alter cached flags.
pub static REWRITE_RULE_SET: Op = Op::function(
    "_rewriting_rule_set",
    "sympy_bela._runtime.rewriting_rule_set",
    &[
        pos("object", Ty::Any),
        pos("left", Ty::Any),
        pos("right", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let state = state(ctx, &a.value(0))?;
        let left = crate::coset::word(&a.value(1))?;
        let right = crate::coset::word(&a.value(2))?;
        let mut rs = state
            .lock()
            .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?;
        if [&left, &right].iter().any(|w| {
            w.0.iter()
                .any(|&(g, e)| g as usize >= rs.rank || e == i64::MIN)
        }) {
            return Err(Error::InvalidArgument(
                "invalid rewriting rule generator or exponent".into(),
            )
            .into());
        }
        rs.rules.insert(left, right);
        Ok(Value::None)
    },
);
pub static REWRITE_RULE_REMOVE: Op = Op::function(
    "_rewriting_rule_remove",
    "sympy_bela._runtime.rewriting_rule_remove",
    &[pos("object", Ty::Any), pos("left", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let state = state(ctx, &a.value(0))?;
        let left = crate::coset::word(&a.value(1))?;
        let mut rs = state
            .lock()
            .map_err(|_| Error::Type("shared rewriting state poisoned".into()))?;
        rs.rules.remove(&left);
        Ok(Value::None)
    },
);

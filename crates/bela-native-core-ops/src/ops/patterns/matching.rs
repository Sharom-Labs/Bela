//! `e.match(pattern, all=False, *, where=None, budget=None)` and
//! `e.find_matches(pattern, /, *, any_of=None, where=None, budget=None)`,
//! both giving `Match` objects.

use std::collections::HashSet;

use bela_core::Error;
use bela_patterns::{
    Memo, Pattern, ScopedHooks, Scopes, each_match, each_part_match, first_match, scope,
};

use super::budget::budget;
use super::hooks::{HostHooks, pattern};
use super::match_value::PatternMatch;
use crate::op::{Kind, Lit, Op, Param, Ty, kwonly, posonly};
use crate::{Ctx, Result, Value};

const RECEIVER: Param = posonly("e", Ty::Expr);

pub static MATCH: Op = Op::function(
    "native.match",
    "sympy_bela.Expression.match",
    &[
        RECEIVER,
        posonly("pattern", Ty::Any),
        kwonly("all", Ty::Truthy, Lit::Bool(false)),
        kwonly("where", Ty::Any, Lit::None),
        kwonly("budget", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        let p = pattern(c, &a.value(1))?;
        let all = a.truthy(c, 2)?;
        let budget = budget(c, &a.value(4))?.engine();
        let mut hooks = HostHooks::new(c);
        let condition = hooks.condition_of(&a.value(3))?;
        let condition = condition.as_ref();
        if !all {
            let found = hooks.run(|h| {
                let mut memo = Memo::new(h);
                first_match(&p, condition, &e, &mut memo, &budget)
            })?;
            return Ok(found.map_or(Value::None, |b| PatternMatch::value(e.clone(), b)));
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        hooks.run(|h| {
            let mut memo = Memo::new(h);
            each_match(&p, condition, &e, &mut memo, &budget, &mut |b| {
                if seen.insert(b.clone()) {
                    out.push(PatternMatch::value(e.clone(), b));
                }
                Ok(false)
            })
        })?;
        let mut items = out.into_iter();
        Ok(Value::iter(move || Ok(items.next())))
    },
);

/// The patterns of a query given as exactly one of a positional pattern
/// and `any_of=` (an iterable of patterns).
pub fn one_or_any(
    c: &Ctx<'_>,
    positional: Option<Value>,
    any_of: &Value,
    op: &str,
) -> Result<Vec<Value>> {
    match (positional, any_of) {
        (Some(p), Value::None) => Ok(vec![p]),
        (None, Value::None) => Err(Error::Type(format!(
            "{op}() needs a query: pass one by position, or several as any_of=[...]"
        ))
        .into()),
        (Some(_), _) => Err(Error::Type(format!(
            "{op}() takes one query by position or several as any_of=, not both"
        ))
        .into()),
        (None, many) => patterns_of(c, many, "any_of"),
    }
}

/// The items of `any_of=` or `all_of=`: an iterable (not a bare
/// expression, which would be one query).
pub fn patterns_of(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Vec<Value>> {
    let items = match v {
        Value::List(items) | Value::Tuple(items) => items.clone(),
        Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            return Err(Error::Type(format!(
                "{name}= takes an iterable of queries, such as [sin, cos]"
            ))
            .into());
        }
        other => match c.items(other)? {
            Some(crate::context::Items::Sequence(items) | crate::context::Items::Set(items)) => {
                items
            }
            _ => {
                return Err(Error::Type(format!(
                    "{name}= takes an iterable of queries, such as [sin, cos]"
                ))
                .into());
            }
        },
    };
    if items.is_empty() {
        return Err(Error::InvalidArgument(format!("{name}= is empty")).into());
    }
    Ok(items)
}

pub static FIND_MATCHES: Op = Op::function(
    "native.find_matches",
    "sympy_bela.Expression.find_matches",
    &[
        RECEIVER,
        Param {
            name: "pattern",
            kind: Kind::PositionalOnly,
            ty: Ty::Any,
            default: Some(Lit::None),
        },
        kwonly("any_of", Ty::Any, Lit::None),
        kwonly("where", Ty::Any, Lit::None),
        kwonly("budget", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let root = a.expr(c, 0)?;
        let given = a.given(1).map(|_| a.value(1));
        let patterns = one_or_any(c, given, &a.value(2), "find_matches")?
            .iter()
            .map(|v| pattern(c, v))
            .collect::<Result<Vec<Pattern>>>()?;
        let budget = budget(c, &a.value(4))?.engine();
        let mut hooks = HostHooks::new(c);
        let condition = hooks.condition_of(&a.value(3))?;
        let condition = condition.as_ref();
        let mut out: Vec<Value> = Vec::new();
        hooks.run(|h| {
            let mut memo = Memo::new(h);
            // The same places and bound variables as `replace_matching`.
            let scopes = Scopes::default();
            let mut h = ScopedHooks::new(&mut memo, &scopes);
            let mut seen = HashSet::new();
            for node in scope::places(&root, &scopes)? {
                // Alike under different binders: one subexpression.
                if seen.contains(&scopes.show(&node)?) {
                    continue;
                }
                // A node counts once: the first pattern that matches it.
                for p in &patterns {
                    if each_part_match(p, condition, &node, &mut h, &budget, &mut |part, _, b| {
                        let shown = scopes.shown(part);
                        seen.insert(scopes.show(&node)?);
                        out.push(PatternMatch::value(shown.show(part)?, shown.bindings(&b)?));
                        Ok(true)
                    })? {
                        break;
                    }
                }
            }
            Ok(())
        })?;
        let mut items = out.into_iter();
        Ok(Value::iter(move || Ok(items.next())))
    },
);

crate::register_ops! { MATCH, FIND_MATCHES }

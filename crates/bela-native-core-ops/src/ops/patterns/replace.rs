//! The pattern path of `e.replace_matching` (the operation is in
//! `structure::edit`): a pattern with variables and its replacement (a
//! value, a template or a function of the bindings) with an optional
//! `where=` condition, or a rule set (an ordered iterable of `Rule`s);
//! `repeat=True` within `budget=`; `checked=True` with `given=` facts.

use bela_core::{Error, Expr};
use bela_patterns::{Assumptions, Order, replace_matching};

use super::budget::budget;
use super::hooks::{HostHooks, pattern, rule, rule_set};
use crate::bind::Args;
use crate::{Ctx, Result, Value};

/// The parameter positions of `replace_matching`.
pub mod at {
    pub const QUERY: usize = 1;
    pub const REPLACEMENT: usize = 2;
    pub const ORDER: usize = 3;
    pub const REPEAT: usize = 4;
    pub const WHERE: usize = 5;
    pub const CHECKED: usize = 6;
    pub const GIVEN: usize = 7;
    pub const BUDGET: usize = 8;
}

/// A traversal order name.
fn order(c: &Ctx<'_>, v: &Value) -> Result<Order> {
    match c.string(v, "order")?.as_str() {
        "preorder" => Ok(Order::Preorder),
        "postorder" => Ok(Order::Postorder),
        other => Err(Error::InvalidArgument(format!(
            "order must be \"preorder\" or \"postorder\", not {other:?}"
        ))
        .into()),
    }
}

/// Whether a query value is a pattern with pattern variables.
fn is_pattern(c: &Ctx<'_>, q: &Value) -> Result<bool> {
    Ok(matches!(q, Value::Expr(_)) && !pattern(c, q)?.is_literal())
}

/// The facts of `given=`: an iterable of conditions.
pub fn given(c: &Ctx<'_>, v: &Value) -> Result<Assumptions> {
    let items = match v {
        Value::None => Vec::new(),
        Value::Expr(e) => vec![Value::Expr(e.clone())],
        Value::List(items) | Value::Tuple(items) | Value::Set(items) => items.clone(),
        other => match c.items(other)? {
            Some(crate::context::Items::Sequence(items) | crate::context::Items::Set(items)) => {
                items
            }
            _ => {
                return Err(Error::Type(
                    "given= takes an iterable of conditions, such as [0 < w]".into(),
                )
                .into());
            }
        },
    };
    let facts = items
        .iter()
        .map(|x| match x {
            Value::Expr(e) => Ok(e.clone()),
            Value::Bool(_) => {
                Err(Error::Type("given= takes symbolic conditions, not Python bools".into()).into())
            }
            other => c.sympify_expr(other),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Assumptions::new(c.core, &facts)?)
}

/// `replace_matching(e, q, value_or_function, order, *, repeat, where,
/// checked, given, budget)` by the pattern engine, or None when the query
/// is a plain subexpression, type, head or predicate with none of the
/// engine's options (the structure path).
pub fn run(c: &Ctx<'_>, root: &Expr, a: &Args) -> Result<Option<Value>> {
    let query = a.value(at::QUERY);
    let replacement_given = a.given(at::REPLACEMENT).is_some();
    let repeat = a.truthy(c, at::REPEAT)?;
    let checked = a.truthy(c, at::CHECKED)?;
    let condition = a.value(at::WHERE);
    let mut hooks = HostHooks::new(c);
    let rules = if replacement_given {
        None
    } else {
        rule_set(c, &mut hooks, &query)?
    };
    let engine_options =
        repeat || checked || a.given(at::BUDGET).is_some() || !matches!(condition, Value::None);
    if rules.is_none() && !engine_options && !is_pattern(c, &query)? {
        return Ok(None);
    }
    if a.given(at::GIVEN).is_some() && !checked {
        return Err(Error::Type(
            "given= feeds the proof of checked=True; pass checked=True".into(),
        )
        .into());
    }
    let rules = match rules {
        Some(rules) => {
            if !matches!(condition, Value::None) {
                return Err(Error::Type(
                    "with a rule set, each Rule carries its own where=".into(),
                )
                .into());
            }
            rules
        }
        None => {
            if !replacement_given {
                return Err(Error::Type(
                    "replace_matching needs a replacement, or a rule set (a list of Rules)".into(),
                )
                .into());
            }
            vec![rule(
                c,
                &mut hooks,
                &query,
                &a.value(at::REPLACEMENT),
                &condition,
            )?]
        }
    };
    let order = order(c, &a.value(at::ORDER))?;
    let budget = budget(c, &a.value(at::BUDGET))?.engine();
    let facts = if checked {
        Some(given(c, &a.value(at::GIVEN))?)
    } else {
        None
    };
    let result =
        hooks.run(|h| replace_matching(root, &rules, order, repeat, &budget, h, facts.as_ref()))?;
    Ok(Some(Value::Expr(result)))
}

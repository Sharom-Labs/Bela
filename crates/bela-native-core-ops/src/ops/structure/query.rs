//! Queries shared by `find`, `find_positions`, `count`, `has` and
//! `replace_matching`: a subexpression, a type or head, or a predicate.

use bela_core::hash::ExprMap;
use bela_core::{Error, Expr};

use super::head;
use crate::{Ctx, Result, Value};

#[derive(Clone)]
pub enum Query {
    /// Equal to this subexpression.
    Node(Expr),
    /// Has the head of this template node.
    Head(Expr),
    /// An instance of a host type or a class named natively.
    Type(Value),
    /// A host callable, called with the node's native view.
    Predicate(Value),
    /// An expression with pattern variables, matched structurally against
    /// whole nodes (`bela-patterns`).
    Pattern(bela_patterns::Pattern),
    /// Any of several queries (`any_of=`): a node matching several counts
    /// once.
    AnyOf(Vec<Query>),
}

impl Query {
    /// The query of `has`, `count` and `find`: exactly one of a positional
    /// query and `any_of=`.
    pub fn one_or_any(
        c: &Ctx<'_>,
        positional: Option<Value>,
        any_of: &Value,
        op: &str,
    ) -> Result<Query> {
        let items = crate::ops::patterns::matching::one_or_any(c, positional, any_of, op)?;
        if items.len() == 1 && matches!(any_of, Value::None) {
            return Query::from_value(c, &items[0]);
        }
        Ok(Query::AnyOf(
            items
                .iter()
                .map(|v| Query::from_value(c, v))
                .collect::<Result<_>>()?,
        ))
    }

    pub fn from_value(c: &Ctx<'_>, v: &Value) -> Result<Query> {
        if let Some(h) = head::HEAD.get(v) {
            return Ok(Query::Head(h.template().clone()));
        }
        // A function value (`sin`, `Function("f")`, one with options fixed,
        // a dialect class such as `sp.sin`) queries by its head: never as a
        // type or a predicate, which would call back into the host for
        // every node.
        if let Some(f) = head::function_of(c, v) {
            return Ok(Query::Head(head::of_function(c, &f)?));
        }
        match v {
            Value::Expr(e) => {
                let pattern = bela_patterns::Pattern::new(e.clone())?;
                return Ok(if pattern.is_literal() {
                    Query::Node(e.clone())
                } else {
                    Query::Pattern(pattern)
                });
            }
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
                return Ok(Query::Node(c.convert(v)?));
            }
            _ => {}
        }
        if c.host.is_type(v) {
            return Ok(Query::Type(v.clone()));
        }
        if c.host.is_callable(v) {
            return Ok(Query::Predicate(v.clone()));
        }
        match c.sympify_expr(v) {
            Ok(e) => Ok(Query::Node(e)),
            Err(_) => Err(Error::Type(
                "a query is a subexpression, a type or head, or a predicate".into(),
            )
            .into()),
        }
    }
}

/// Tests nodes against a query, at most once per distinct node.
pub struct Matcher {
    query: Query,
    memo: ExprMap<bool>,
}

impl Matcher {
    pub fn new(query: Query) -> Self {
        Matcher {
            query,
            memo: ExprMap::default(),
        }
    }

    pub fn test(&mut self, c: &Ctx<'_>, e: &Expr) -> Result<bool> {
        if let Some(hit) = quick(&self.query, e) {
            return Ok(hit);
        }
        if let Some(hit) = self.memo.get(e) {
            return Ok(*hit);
        }
        let hit = evaluate(c, &self.query, e)?;
        self.memo.insert(e.clone(), hit);
        Ok(hit)
    }

    /// The results of [`Matcher::test`] for distinct `nodes`, asking the
    /// host about types in one call.
    pub fn test_all(&mut self, c: &Ctx<'_>, nodes: &[Expr]) -> Result<Vec<bool>> {
        if let Query::Type(t) = &self.query {
            return c.host.instances(nodes, std::slice::from_ref(t));
        }
        nodes.iter().map(|n| self.test(c, n)).collect()
    }
}

/// The answer of a query decided without the host: plain subexpressions,
/// heads, and any-of queries made of them.
fn quick(q: &Query, e: &Expr) -> Option<bool> {
    match q {
        Query::Node(q) => Some(e == q),
        Query::Head(t) => Some(head::same(e, t)),
        Query::AnyOf(qs) => {
            for q in qs {
                if quick(q, e)? {
                    return Some(true);
                }
            }
            Some(false)
        }
        _ => None,
    }
}

/// Whether `e` matches `q`.
fn evaluate(c: &Ctx<'_>, q: &Query, e: &Expr) -> Result<bool> {
    if let Some(hit) = quick(q, e) {
        return Ok(hit);
    }
    Ok(match q {
        Query::Type(t) => c
            .host
            .instances(std::slice::from_ref(e), std::slice::from_ref(t))?
            .first()
            .copied()
            .unwrap_or(false),
        Query::Predicate(f) => {
            let answer = c.host.call_native_view(f, vec![Value::Expr(e.clone())])?;
            predicate_answer(c, f, &answer)?
        }
        Query::Pattern(p) => {
            let budget = bela_patterns::Budget::new(crate::ops::patterns::hooks::DEFAULT_WORK);
            crate::ops::patterns::hooks::HostHooks::new(c)
                .run(|h| bela_patterns::first_match(p, None, e, h, &budget))?
                .is_some()
        }
        Query::AnyOf(qs) => {
            for q in qs {
                if evaluate(c, q, e)? {
                    return Ok(true);
                }
            }
            false
        }
        Query::Node(_) | Query::Head(_) => unreachable!("decided without the host"),
    })
}

/// The truth of a predicate's answer: `True` or `False` (a bool or the
/// true and false expressions). Deciding whether any other value is true
/// can cost far more than the query (a nonzero test of a shared
/// expression), and is not what a predicate means.
pub fn predicate_answer(c: &Ctx<'_>, predicate: &Value, answer: &Value) -> Result<bool> {
    match answer {
        Value::Bool(b) => return Ok(*b),
        Value::Expr(e) => match e.node() {
            bela_core::Node::Special(bela_core::Special::True) => return Ok(true),
            bela_core::Node::Special(bela_core::Special::False) => return Ok(false),
            _ => {}
        },
        _ => {}
    }
    let name = c.host.repr(predicate).unwrap_or_else(|_| "the predicate".into());
    Err(Error::Type(format!(
        "a predicate returns True or False; {name} returned a {}",
        c.host.type_name(answer)
    ))
    .into())
}

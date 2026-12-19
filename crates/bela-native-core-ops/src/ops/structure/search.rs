//! `walk`, `find`, `find_positions`, `count` and `has`.

use bela_core::hash::ExprMap;
use bela_core::{Error, Expr, Special};

use super::query::{Matcher, Query};
use super::traversal::{Walk, distinct, occurrences, path_value};
use crate::bind::Args;
use crate::op::{Kind, Lit, Op, Param, Ty, kwonly, opt, posonly};

/// The positional query of `has`, `count` and `find`, which `any_of=` (or
/// `all_of=`) may replace.
const QUERY: Param = Param {
    name: "q",
    kind: Kind::PositionalOnly,
    ty: Ty::Any,
    default: Some(Lit::None),
};
use crate::{Ctx, Result, Value};

const RECEIVER: crate::op::Param = posonly("e", Ty::Expr);

pub static WALK: Op = Op::function(
    "native.walk",
    "sympy_bela.Expression.walk",
    &[
        RECEIVER,
        opt("order", Ty::Str, Lit::Str("preorder")),
        opt("unique", Ty::Truthy, Lit::Bool(false)),
        opt("positions", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    walk,
);

pub static FIND: Op = Op::function(
    "native.find",
    "sympy_bela.Expression.find",
    &[RECEIVER, QUERY, kwonly("any_of", Ty::Any, Lit::None)],
    Ty::Any,
    find,
);

pub static FIND_POSITIONS: Op = Op::function(
    "native.find_positions",
    "sympy_bela.Expression.find_positions",
    &[
        RECEIVER,
        posonly("q", Ty::Any),
        opt("per_unique_match", Ty::Any, Lit::Float(f64::INFINITY)),
    ],
    Ty::Any,
    find_positions,
);

pub static COUNT: Op = Op::function(
    "native.count",
    "sympy_bela.Expression.count",
    &[RECEIVER, QUERY, kwonly("any_of", Ty::Any, Lit::None)],
    Ty::Int,
    count,
);

pub static HAS: Op = Op::function(
    "native.has",
    "sympy_bela.Expression.has",
    &[
        RECEIVER,
        QUERY,
        kwonly("any_of", Ty::Any, Lit::None),
        kwonly("all_of", Ty::Any, Lit::None),
    ],
    Ty::Truthy,
    has,
);

crate::register_ops! { WALK, FIND, FIND_POSITIONS, COUNT, HAS }

/// Whether a traversal order names postorder.
pub fn postorder(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    match c.string(v, "order")?.as_str() {
        "preorder" => Ok(false),
        "postorder" => Ok(true),
        other => Err(Error::InvalidArgument(format!(
            "order must be \"preorder\" or \"postorder\", not {other:?}"
        ))
        .into()),
    }
}

fn walk(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.expr(c, 0)?;
    let post = postorder(c, &a.value(1))?;
    let unique = a.truthy(c, 2)?;
    let positions = a.truthy(c, 3)?;
    let mut steps = Walk::new(root, post, unique);
    Ok(Value::iter(move || {
        Ok(steps.next().map(|(e, path)| {
            if positions {
                Value::Tuple(vec![Value::Expr(e), path_value(&path)])
            } else {
                Value::Expr(e)
            }
        }))
    }))
}

/// The distinct matches of `q` in `root`, in preorder of first occurrence,
/// with their occurrence counts.
fn matches(c: &Ctx<'_>, root: &Expr, query: Query) -> Result<Vec<(Expr, Value)>> {
    let counts = occurrences(root);
    if let Query::Node(q) = &query {
        return Ok(counts
            .get(q)
            .map(|n| vec![(q.clone(), n.value())])
            .unwrap_or_default());
    }
    let nodes = distinct(root);
    let hits = Matcher::new(query).test_all(c, &nodes)?;
    Ok(nodes
        .into_iter()
        .zip(hits)
        .filter(|(_, hit)| *hit)
        .map(|(e, _)| {
            let n = counts[&e].value();
            (e, n)
        })
        .collect())
}

/// The query of `find` and `count`: the positional one or `any_of=`.
fn query(c: &Ctx<'_>, a: &Args, op: &str) -> Result<Query> {
    Query::one_or_any(c, a.given(1).map(|_| a.value(1)), &a.value(2), op)
}

fn find(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let found = matches(c, &a.expr(c, 0)?, query(c, a, "find")?)?;
    let mut items = found.into_iter();
    Ok(Value::iter(move || {
        Ok(items
            .next()
            .map(|(e, n)| Value::Tuple(vec![Value::Expr(e), n])))
    }))
}

fn count(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.expr(c, 0)?;
    let query = query(c, a, "count")?;
    let counts = occurrences(&root);
    let mut total = super::traversal::Tally::ZERO;
    if let Query::Node(q) = &query {
        if let Some(n) = counts.get(q) {
            total.add(n);
        }
        return Ok(total.value());
    }
    let nodes = distinct(&root);
    let hits = Matcher::new(query).test_all(c, &nodes)?;
    for (e, hit) in nodes.iter().zip(hits) {
        if hit {
            total.add(&counts[e]);
        }
    }
    Ok(total.value())
}

/// Whether some node of `root` matches `query`.
fn has_one(c: &Ctx<'_>, root: &Expr, query: Query) -> Result<bool> {
    let mut matcher = Matcher::new(query);
    for (e, _) in Walk::new(root.clone(), false, true) {
        if matcher.test(c, &e)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn has(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.expr(c, 0)?;
    let all_of = a.value(3);
    if matches!(all_of, Value::None) {
        let query = Query::one_or_any(c, a.given(1).map(|_| a.value(1)), &a.value(2), "has")?;
        return Ok(Value::Bool(has_one(c, &root, query)?));
    }
    if a.given(1).is_some() || !matches!(a.value(2), Value::None) {
        return Err(Error::Type(
            "has() takes exactly one of a query by position, any_of= and all_of=".into(),
        )
        .into());
    }
    // Every pattern occurs somewhere in `root`.
    for q in crate::ops::patterns::matching::patterns_of(c, &all_of, "all_of")? {
        if !has_one(c, &root, Query::from_value(c, &q)?)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

/// `per_unique_match`: None for no limit.
fn limit(c: &Ctx<'_>, v: &Value) -> Result<Option<u64>> {
    let unlimited = || Ok(None);
    match v {
        Value::Bool(_) => Err(Error::Type(
            "per_unique_match must be an integer or infinity, not a bool".into(),
        )
        .into()),
        Value::Float(x) if *x == f64::INFINITY => unlimited(),
        Value::Expr(e) if matches!(e.node(), bela_core::Node::Special(Special::Infinity)) => {
            unlimited()
        }
        Value::Int(_) | Value::Expr(_) => {
            let n = c.index(v, "per_unique_match")?;
            u64::try_from(n).map(Some).map_err(|_| {
                Error::InvalidArgument("per_unique_match must not be negative".into()).into()
            })
        }
        _ => Err(Error::Type("per_unique_match must be an integer or infinity".into()).into()),
    }
}

struct Positions {
    stack: Vec<(Expr, Vec<usize>)>,
    matcher: Matcher,
    limit: Option<u64>,
    entries: ExprMap<u64>,
}

impl Positions {
    /// The next match in preorder. With a limit, a subtree already entered
    /// `limit` times is skipped: every match inside it has been yielded
    /// that many times.
    fn next(&mut self, c: &Ctx<'_>) -> Result<Option<Value>> {
        while let Some((e, path)) = self.stack.pop() {
            if let Some(limit) = self.limit {
                let entered = self.entries.entry(e.clone()).or_insert(0);
                if *entered >= limit {
                    continue;
                }
                *entered += 1;
            }
            for (i, arg) in e.args().iter().enumerate().rev() {
                let mut p = path.clone();
                p.push(i);
                self.stack.push((arg.clone(), p));
            }
            if self.matcher.test(c, &e)? {
                return Ok(Some(Value::Tuple(vec![Value::Expr(e), path_value(&path)])));
            }
        }
        Ok(None)
    }
}

fn find_positions(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.expr(c, 0)?;
    let query = Query::from_value(c, &a.value(1))?;
    let limit = limit(c, &a.value(2))?;
    let mut state = Positions {
        stack: vec![(root, Vec::new())],
        matcher: Matcher::new(query),
        limit,
        entries: ExprMap::default(),
    };
    Ok(Value::iter(move || {
        crate::iter_host::iter_ctx(|c| state.next(c))
    }))
}

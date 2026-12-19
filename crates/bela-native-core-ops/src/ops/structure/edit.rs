//! Reading and replacing subexpressions: `at`, `replace_at` and
//! `replace_matching`. Rebuilt nodes re-run construction rules.

use bela_core::hash::ExprMap;
use bela_core::{Error, Expr};
use bela_patterns::scope::{self, Rewriter};
use bela_patterns::{Order, Scopes};

use super::query::{Matcher, Query};
use super::search::postorder;
use super::traversal::Path;
use crate::bind::Args;
use crate::op::{Lit, Op, Ty, opt, posonly};
use crate::{Ctx, Result, Value};

const RECEIVER: crate::op::Param = posonly("e", Ty::Expr);

pub static AT: Op = Op::function(
    "native.at",
    "sympy_bela.Expression.at",
    &[RECEIVER, posonly("path", Ty::Any)],
    Ty::Expr,
    at,
);

pub static REPLACE_AT: Op = Op::function(
    "native.replace_at",
    "sympy_bela.Expression.replace_at",
    &[
        RECEIVER,
        posonly("paths", Ty::Any),
        posonly("value_or_function", Ty::Any),
    ],
    Ty::Expr,
    replace_at,
);

pub static REPLACE_MATCHING: Op = Op::function(
    "native.replace_matching",
    "sympy_bela.Expression.replace_matching",
    &[
        RECEIVER,
        posonly("q", Ty::Any),
        // Omitted with a rule set (an ordered iterable of Rules).
        crate::op::Param {
            name: "value_or_function",
            kind: crate::op::Kind::PositionalOnly,
            ty: Ty::Any,
            default: Some(Lit::None),
        },
        opt("order", Ty::Str, Lit::Str("postorder")),
        crate::op::kwonly("repeat", Ty::Truthy, Lit::Bool(false)),
        crate::op::kwonly("where", Ty::Any, Lit::None),
        crate::op::kwonly("checked", Ty::Truthy, Lit::Bool(false)),
        crate::op::kwonly("given", Ty::Any, Lit::EmptyTuple),
        crate::op::kwonly("budget", Ty::Any, Lit::None),
    ],
    Ty::Expr,
    replace_matching,
);

crate::register_ops! { AT, REPLACE_AT, REPLACE_MATCHING }

/// A path: a sequence of argument indices.
fn path(c: &Ctx<'_>, v: &Value) -> Result<Path> {
    let items = crate::context::expression_args::items(c, v)
        .map_err(|_| Error::Type("a path is a tuple of argument indices".into()))?;
    items
        .iter()
        .map(|i| {
            if matches!(i, Value::Bool(_)) {
                return Err(
                    Error::Type("a path index must be an integer, not a bool".into()).into(),
                );
            }
            let i = c.index(i, "path")?;
            usize::try_from(i)
                .map_err(|_| Error::Index(format!("path index {i} is negative")).into())
        })
        .collect()
}

/// The subexpression of `e` at `path`.
pub fn subexpression(e: &Expr, path: &[usize]) -> Result<Expr> {
    let mut node = e.clone();
    for (depth, &i) in path.iter().enumerate() {
        let Some(child) = node.args().get(i).cloned() else {
            return Err(Error::Index(format!(
                "path {path:?} leaves the expression at position {depth}: the node there has {} arguments",
                node.args().len()
            ))
            .into());
        };
        node = child;
    }
    Ok(node)
}

fn at(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    Ok(Value::Expr(subexpression(&e, &path(c, &a.value(1))?)?))
}

/// A replacement: a fixed expression, or a function of the replaced node.
enum Replacement {
    Value(Expr),
    Function(Value, ExprMap<Expr>),
}

impl Replacement {
    fn new(c: &Ctx<'_>, v: &Value) -> Result<Self> {
        if !matches!(
            v,
            Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)
        ) && c.host.is_callable(v)
        {
            return Ok(Replacement::Function(v.clone(), ExprMap::default()));
        }
        Ok(Replacement::Value(crate::ops::patterns::rule::template(
            c, v,
        )?))
    }

    fn is_function(&self) -> bool {
        matches!(self, Replacement::Function(..))
    }

    /// The replacement of `node`; a function runs once per distinct node.
    fn of(&mut self, c: &Ctx<'_>, node: &Expr) -> Result<Expr> {
        match self {
            Replacement::Value(e) => Ok(e.clone()),
            Replacement::Function(f, memo) => {
                if let Some(done) = memo.get(node) {
                    return Ok(done.clone());
                }
                let result = c
                    .host
                    .call_native_view(f, vec![Value::Expr(node.clone())])?;
                let result = crate::ops::patterns::hooks::answer(c, &result)?;
                memo.insert(node.clone(), result.clone());
                Ok(result)
            }
        }
    }
}

/// `e` with the subexpressions at the sorted, prefix-free `paths` (all
/// below depth `depth`) replaced.
fn replace_paths(
    c: &Ctx<'_>,
    e: &Expr,
    depth: usize,
    paths: &[Path],
    replacement: &mut Replacement,
) -> Result<Expr> {
    if paths.len() == 1 && paths[0].len() == depth {
        return replacement.of(c, e);
    }
    let mut args = e.args().to_vec();
    let mut rest = paths;
    while let Some(first) = rest.first() {
        let i = first[depth];
        let n = rest.iter().take_while(|p| p[depth] == i).count();
        let Some(child) = args.get(i).cloned() else {
            return Err(Error::Index(format!(
                "path {first:?} leaves the expression at position {depth}: the node there has {} arguments",
                args.len()
            ))
            .into());
        };
        args[i] = replace_paths(c, &child, depth + 1, &rest[..n], replacement)?;
        rest = &rest[n..];
    }
    rebuild(c, e, args)
}

/// `e` with these arguments, re-running construction rules; `e` itself if
/// none changed.
fn rebuild(c: &Ctx<'_>, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
    if args.as_slice() == e.args() {
        return Ok(e.clone());
    }
    super::head::apply(c.core, e, args)
}

fn replace_at(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let mut paths = crate::context::expression_args::items(c, &a.value(1))?
        .iter()
        .map(|p| path(c, p))
        .collect::<Result<Vec<_>>>()?;
    paths.sort();
    paths.dedup();
    if let Some(w) = paths.windows(2).find(|w| w[1].starts_with(&w[0])) {
        return Err(Error::InvalidArgument(format!(
            "paths {:?} and {:?} overlap: one is inside the other",
            w[0], w[1]
        ))
        .into());
    }
    let mut replacement = Replacement::new(c, &a.value(2))?;
    if paths.is_empty() {
        return Ok(Value::Expr(e));
    }
    Ok(Value::Expr(replace_paths(
        c,
        &e,
        0,
        &paths,
        &mut replacement,
    )?))
}

fn replace_matching(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.expr(c, 0)?;
    // Patterns, rule sets, conditions, repetition, checking and budgets:
    // the pattern engine.
    if let Some(result) = crate::ops::patterns::replace::run(c, &root, a)? {
        return Ok(result);
    }
    if a.given(2).is_none() {
        return Err(Error::Type(
            "replace_matching needs a replacement, or a rule set (a list of Rules)".into(),
        )
        .into());
    }
    let query = Query::from_value(c, &a.value(1))?;
    let order = if postorder(c, &a.value(3))? {
        Order::Postorder
    } else {
        Order::Preorder
    };
    let scopes = Scopes::default();
    let mut edit = Edit {
        c,
        literal: matches!(query, Query::Node(_)),
        matcher: Matcher::new(query),
        replacement: Replacement::new(c, &a.value(2))?,
        scopes: &scopes,
    };
    Ok(Value::Expr(scope::pass(&root, order, &scopes, &mut edit)?))
}

/// Replacement of the nodes a plain query matches.
struct Edit<'a, 'h> {
    c: &'a Ctx<'h>,
    /// Whether the query is a subexpression, whose symbols are free.
    literal: bool,
    matcher: Matcher,
    replacement: Replacement,
    scopes: &'a Scopes,
}

impl Rewriter<crate::NativeError> for Edit<'_, '_> {
    fn enter(&mut self, _: &Expr, _: bool) -> Result<bool> {
        Ok(true)
    }

    fn rewrite(&mut self, e: &Expr) -> Result<Option<Expr>> {
        if self.literal && !self.matcher.test(self.c, e)? {
            return Ok(None);
        }
        let shown = self.scopes.shown(e);
        let node = shown.show(e)?;
        if !self.literal && !self.matcher.test(self.c, &node)? {
            return Ok(None);
        }
        Ok(Some(match self.replacement.of(self.c, &node)? {
            new if self.replacement.is_function() => shown.hide(&new)?,
            new => new,
        }))
    }

    fn rebuild(&mut self, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        rebuild(self.c, e, args)
    }
}

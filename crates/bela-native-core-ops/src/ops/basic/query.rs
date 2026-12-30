//! `Basic`'s queries over an expression's nodes: `atoms`, `has`, `find`,
//! `count`, and pattern matching (`match`, `matches`).
//!
//! Type patterns are classes: a host's class objects (Python's, with
//! `isinstance`'s own rules) or native classes by name ([`Value::Class`],
//! tested against the node's SymPy classes). The host answers which nodes
//! are instances ([`crate::Host::instances`]) in one call per query.

use bela_core::hash::ExprMap;
use bela_core::order::sympy_args;
use bela_core::{Expr, Repl, traverse};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs};
use crate::ops::structure::traversal::Tally;
use crate::value::Value;

const SELF: Param = pos("self", Ty::Basic);

pub static ATOMS: Op = Op::method(
    "Basic.atoms",
    "sympy.core.basic.Basic.atoms",
    "Basic",
    &[SELF, varargs("types", Ty::Any)],
    Ty::Any,
    atoms,
);

pub static HAS: Op = Op::method(
    "Basic.has",
    "sympy.core.basic.Basic.has",
    "Basic",
    &[SELF, varargs("patterns", Ty::Any)],
    Ty::Truthy,
    has,
);

pub static FIND: Op = Op::method(
    "Basic.find",
    "sympy.core.basic.Basic.find",
    "Basic",
    &[
        SELF,
        pos("query", Ty::Any),
        opt("group", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    find,
)
.source_documentation(Some(
    "Find all subexpressions matching a query.\n\n\
     A callable query is asked once for each distinct subexpression, however \
     often it occurs.",
));

pub static COUNT: Op = Op::method(
    "Basic.count",
    "sympy.core.basic.Basic.count",
    "Basic",
    &[SELF, pos("query", Ty::Any)],
    Ty::Int,
    count,
)
.source_documentation(Some(
    "Count the number of matching subexpressions.\n\n\
     Every occurrence counts. A callable query is asked once for each \
     distinct subexpression, however often it occurs.",
));

pub static MATCH: Op = Op::method(
    "Basic.match",
    "sympy.core.basic.Basic.match",
    "Basic",
    &[
        SELF,
        pos("pattern", Ty::Expr),
        opt("old", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    match_,
);

pub static MATCHES: Op = Op::method(
    "Basic.matches",
    "sympy.core.basic.Basic.matches",
    "Basic",
    &[
        SELF,
        pos("expr", Ty::Expr),
        opt("repl_dict", Ty::Any, Lit::None),
        opt("old", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    matches,
);

/// The distinct nodes of `e` through SymPy's arguments (preorder).
fn public_nodes(e: Expr) -> Vec<Expr> {
    let mut seen = bela_core::hash::ExprSet::default();
    let mut out = vec![];
    let mut stack = vec![e];
    while let Some(n) = stack.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        stack.extend(sympy_args(&n).into_iter().rev());
        out.push(n);
    }
    out
}

/// The distinct subexpressions in pre-order, with how often
/// each occurs in the tree.
fn occurrences(root: Expr) -> (Vec<Expr>, Vec<Tally>) {
    let mut index = ExprMap::<usize>::default();
    let mut nodes: Vec<Expr> = vec![];
    let mut args: Vec<Vec<Expr>> = vec![];
    // Post-order positions, so that every node comes after its arguments.
    let mut finished = vec![];
    let mut stack = vec![(root, false)];
    while let Some((n, done)) = stack.pop() {
        if done {
            finished.push(index[&n]);
        } else if !index.contains_key(&n) {
            index.insert(n.clone(), nodes.len());
            let own = sympy_args(&n);
            nodes.push(n.clone());
            stack.push((n, true));
            stack.extend(own.iter().rev().map(|a| (a.clone(), false)));
            args.push(own);
        }
    }
    let mut counts = vec![Tally::ZERO; nodes.len()];
    counts[0] = Tally::Small(1);
    for i in finished.into_iter().rev() {
        let count = counts[i].clone();
        for a in &args[i] {
            counts[index[a]].add(&count);
        }
    }
    (nodes, counts)
}

/// Every occurrence in a small tree, in pre-order.
fn few_occurrences(root: &Expr) -> Option<Vec<Expr>> {
    let mut out: Vec<Expr> = vec![];
    let mut stack = vec![root.clone()];
    while let Some(n) = stack.pop() {
        if out.len() == 64 {
            return None;
        }
        if !n.args().is_empty() {
            stack.extend(sympy_args(&n).into_iter().rev());
        }
        out.push(n);
    }
    Some(out)
}

fn set_of(nodes: impl IntoIterator<Item = Expr>) -> Value {
    let mut seen = bela_core::hash::ExprSet::default();
    Value::Set(
        nodes
            .into_iter()
            .filter(|n| seen.insert(n.clone()))
            .map(Value::Expr)
            .collect(),
    )
}

/// `e.atoms(*types)`: the subexpressions that are instances of `types`
/// (classes, or the classes of the instances given), by default the atoms
/// (the nodes without arguments, and wild functions).
fn atoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let nodes = public_nodes(a.basic(ctx, 0)?);
    if !a.varargs.is_empty() {
        let classes = a
            .varargs
            .iter()
            .map(|t| {
                if ctx.host.is_type(t) {
                    Ok(t.clone())
                } else {
                    ctx.host.class_of(t)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let hits = ctx.host.instances(&nodes, &classes)?;
        return Ok(set_of(
            nodes
                .into_iter()
                .zip(hits)
                .filter(|(_, h)| *h)
                .map(|(n, _)| n),
        ));
    }
    // The nodes without arguments, and wild functions among the others
    // (the host is asked only about those).
    let (leaves, inner): (Vec<Expr>, Vec<Expr>) =
        nodes.into_iter().partition(|n| sympy_args(n).is_empty());
    let wild = if inner.is_empty() {
        vec![]
    } else {
        ctx.host
            .instances(&inner, &[Value::Class("WildFunction".into())])?
    };
    Ok(set_of(
        leaves.into_iter().chain(
            inner
                .into_iter()
                .zip(wild)
                .filter(|(_, w)| *w)
                .map(|(n, _)| n),
        ),
    ))
}

/// `e.has(*patterns)`: whether a subexpression equals one of `patterns`
/// (for a sum or product also a part of it: `(x + y + 1).has(x + 1)`) or
/// is an instance of one of the classes among them.
fn has(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.basic(ctx, 0)?;
    let mut nodes: Option<Vec<Expr>> = None;
    for p in &a.varargs {
        let all = || traverse::post_order(std::slice::from_ref(&root));
        if ctx.host.is_type(p) {
            let nodes = nodes.get_or_insert_with(all);
            if ctx
                .host
                .instances(nodes, std::slice::from_ref(p))?
                .contains(&true)
            {
                return Ok(Value::Bool(true));
            }
            continue;
        }
        let Some(p) = ctx.host.try_sympify(ctx.core, p, true)? else {
            continue;
        };
        match &p {
            Value::Expr(pe) => {
                if ctx.core.has_pattern(&root, pe)? {
                    return Ok(Value::Bool(true));
                }
            }
            // A host object without a native node: compared by equality.
            _ => {
                let nodes = nodes.get_or_insert_with(all);
                for n in nodes.iter() {
                    if ctx.host.eq(&Value::Expr(n.clone()), &p)? {
                        return Ok(Value::Bool(true));
                    }
                }
            }
        }
    }
    Ok(Value::Bool(false))
}

/// `find`'s and `count`'s query: a class, a pattern or a predicate.
enum Query {
    Type(Value),
    Pattern(Expr),
    Call(Value),
}

impl Query {
    fn new(ctx: &Ctx<'_>, q: &Value) -> Result<Query> {
        let q = ctx
            .host
            .try_sympify(ctx.core, q, true)?
            .unwrap_or_else(|| q.clone());
        if ctx.host.is_type(&q) {
            return Ok(Query::Type(q));
        }
        Ok(match q {
            Value::Expr(p) => Query::Pattern(p),
            q => Query::Call(q),
        })
    }

    /// Which of `nodes` match.
    fn test(&self, ctx: &Ctx<'_>, nodes: &[Expr]) -> Result<Vec<bool>> {
        match self {
            Query::Type(t) => ctx.host.instances(nodes, std::slice::from_ref(t)),
            Query::Pattern(p) => nodes
                .iter()
                .map(|n| Ok(ctx.core.pattern_match(n, p, false)?.is_some()))
                .collect(),
            Query::Call(f) => nodes
                .iter()
                .map(|n| ctx.truthy(&ctx.host.call(f, vec![Value::Expr(n.clone())])?))
                .collect(),
        }
    }
}

/// `e.find(query, group=False)`: the subexpressions matching `query`, as a
/// set, or with `group` a dict of how often each occurs.
fn find(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.basic(ctx, 0)?;
    let query = Query::new(ctx, &a.value(1))?;
    let group = a.truthy(ctx, 2)?;
    let (nodes, counts) = occurrences(root);
    let hits = query.test(ctx, &nodes)?;
    let found = nodes
        .into_iter()
        .zip(counts)
        .zip(hits)
        .filter_map(|(found, hit)| hit.then_some(found));
    if !group {
        return Ok(Value::Set(found.map(|(n, _)| Value::Expr(n)).collect()));
    }
    Ok(Value::Dict(
        found.map(|(k, c)| (Value::Expr(k), c.value())).collect(),
    ))
}

/// `e.count(query)`: the number of subexpressions matching `query`.
fn count(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let root = a.basic(ctx, 0)?;
    let query = Query::new(ctx, &a.value(1))?;
    // A caller's predicate is asked once for each distinct node.
    if !matches!(query, Query::Call(_))
        && let Some(nodes) = few_occurrences(&root)
    {
        let hits = query.test(ctx, &nodes)?;
        return Ok(Value::int(hits.into_iter().filter(|hit| *hit).count() as i64));
    }
    let (nodes, counts) = occurrences(root);
    let hits = query.test(ctx, &nodes)?;
    let mut total = Tally::ZERO;
    for (count, hit) in counts.iter().zip(hits) {
        if hit {
            total.add(count);
        }
    }
    Ok(total.value())
}

fn repl_value(r: Option<Repl>) -> Value {
    match r {
        None => Value::None,
        Some(r) => Value::Dict(
            r.0.into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
    }
}

/// `e.match(pattern, old=False)`: the values of the pattern's `Wild`s that
/// make it `e`, as a dict, or None.
fn match_(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let p = a.expr(ctx, 1)?;
    let old = a.truthy(ctx, 2)?;
    let r = ctx.core.pattern_match(&e, &p, old)?;
    Ok(repl_value(r))
}

/// `pattern.matches(expr, repl_dict=None, old=False)`: `expr.match(self)`
/// extending the matches `repl_dict`.
fn matches(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.basic(ctx, 0)?;
    let e = a.expr(ctx, 1)?;
    let mut repl = Repl::default();
    let given = a.value(2);
    if !given.is_none() {
        match ctx.items(&given)? {
            Some(Items::Mapping(kv)) => {
                for (k, v) in &kv {
                    repl.insert(&ctx.convert(k)?, &ctx.convert(v)?);
                }
            }
            _ => {
                return Err(NativeError::Core(bela_core::Error::Attribute(format!(
                    "'{}' object has no attribute 'copy'",
                    ctx.host.type_name(&given)
                ))));
            }
        }
    }
    let old = a.truthy(ctx, 3)?;
    let r = ctx.core.pattern_matches(&p, &e, &repl, old)?;
    Ok(repl_value(r))
}

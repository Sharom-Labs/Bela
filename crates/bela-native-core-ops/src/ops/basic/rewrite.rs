//! `Basic.rewrite` over values: SymPy's argument reading (`rewrite(cos)`,
//! `rewrite(sin, cos)`, `rewrite([sin, tan], cos)`, `abs` as `Abs`, the
//! rule's name), the bottom-up traversal of `Basic._rewrite` (the pattern
//! filter, `deep`), and the engine's `_eval_rewrite_as_<rule>` rules.
//!
//! One node is the host's when its class defines the rule itself
//! ([`Host::rewrite_method`]: a Python `_eval_rewrite_as_<name>` method,
//! or an overridden `_eval_rewrite`); otherwise the engine's rule for it
//! applies ([`eval_rewrite`]). Nodes are rebuilt with
//! [`Host::rebuild`] (`self.func(*args)`).
//!
//! [`Host::rewrite_method`]: crate::Host::rewrite_method
//! [`Host::rebuild`]: crate::Host::rebuild

use bela_core::hash::ExprMap;
use bela_core::rewrite::Target;
use bela_core::{Compound, Error, Expr, Node};

use super::SELF;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, varargs, varkw};
use crate::value::Value;

pub static REWRITE: Op = Op::method(
    "Basic.rewrite",
    "sympy.core.basic.Basic.rewrite",
    "Basic",
    &[
        SELF,
        varargs("args", Ty::Any),
        kwonly("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    Ty::Any,
    rewrite,
);

/// The `_eval_rewrite_as_<name>` methods of SymPy that bela lacks (their
/// targets are classes bela doesn't have), by target.
const UNSUPPORTED: &[(&str, &[&str])] = &[("Nor", &["And"]), ("Nand", &["Or"])];

type Hints = Vec<(String, Value)>;

fn hint<'a>(hints: &'a [(String, Value)], k: &str) -> Option<&'a Value> {
    hints.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v)
}

/// SymPy's `iterable(v)` for a pattern argument: its items, or None.
fn pattern_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Some(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        Value::Foreign(_) if !ctx.host.is_type(v) && ctx.string_value(v).is_none() => {
            match ctx.host.items(v)? {
                Some(Items::Sequence(xs) | Items::Set(xs)) => Some(xs),
                _ => None,
            }
        }
        _ => None,
    })
}

/// The `<name>` of `_eval_rewrite_as_<name>` for `rewrite(rule)`.
fn rule_name(ctx: &Ctx<'_>, rule: &Value) -> Result<String> {
    match ctx.string_value(rule) {
        Some(s) => Ok(s),
        None => ctx.host.rewrite_name(rule),
    }
}

/// `e.rewrite(*args, deep=True, **hints)`.
fn rewrite(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let me = a.value(0);
    let n = a.varargs.len();
    if n == 0 {
        return Ok(me);
    }
    let mut rule = a.varargs[n - 1].clone();
    if ctx.host.is_builtin(&rule, "abs") {
        rule = Value::Class("Abs".into());
    }
    let name = rule_name(ctx, &rule)?;
    let method = format!("_eval_rewrite_as_{name}");
    let mut pattern = a.varargs[..n - 1].to_vec();
    let mut hints: Hints = a.varkw.clone();
    if (name == "Sum" || name == "Product") && pattern.is_empty() {
        let deep = a.truthy(ctx, 2)?;
        return rewrite_sum_product(ctx, &me, &name, deep, &hints);
    }
    hints.push(("deep".into(), a.value(2)));
    if !pattern.is_empty() {
        if let Some(items) = pattern_items(ctx, &pattern[0])? {
            pattern = items;
        }
        let root = ctx.basic(&me)?;
        let mut kept = vec![];
        for p in pattern {
            let args = crate::bind::bind(
                &super::HAS,
                vec![Value::Expr(root.clone()), p.clone()],
                Vec::<(String, Value)>::new(),
            )?;
            if ctx.truthy(&super::HAS.run(ctx, &args)?)? {
                kept.push(p);
            }
        }
        if kept.is_empty() {
            return Ok(me);
        }
        pattern = kept;
    }
    rewrite_node(ctx, &me, &pattern, &rule, &method, hints)
}

/// `e._rewrite(pattern, rule, method, **hints)` (`hints` may hold `deep`).
pub fn rewrite_node(
    ctx: &Ctx<'_>,
    e: &Value,
    pattern: &[Value],
    rule: &Value,
    method: &str,
    mut hints: Hints,
) -> Result<Value> {
    let deep = match hints.iter().rposition(|(k, _)| k == "deep") {
        Some(i) => {
            let d = hints.remove(i).1;
            hints.retain(|(k, _)| k != "deep");
            ctx.truthy(&d)?
        }
        None => true,
    };
    let mut known = ExprMap::default();
    walk(ctx, e, pattern, rule, method, &hints, deep, &mut known)
}

/// `known` holds the results of the subexpressions met before.
#[allow(clippy::too_many_arguments)]
fn walk(
    ctx: &Ctx<'_>,
    e: &Value,
    pattern: &[Value],
    rule: &Value,
    method: &str,
    hints: &[(String, Value)],
    deep: bool,
    known: &mut ExprMap<Value>,
) -> Result<Value> {
    let Value::Expr(node) = e else {
        // Not a `Basic` (a host object among the arguments): its own
        // `_rewrite`.
        let kw = hints.to_vec();
        return ctx.host.call_method(
            e,
            "_rewrite",
            vec![
                Value::Tuple(pattern.to_vec()),
                rule.clone(),
                Value::str(method),
            ],
            kw,
        );
    };
    if let Some(done) = known.get(node) {
        return Ok(done.clone());
    }
    let own = node_args(ctx, e, node)?;
    let args = if deep {
        own.iter()
            .map(|a| {
                bela_core::recursion::nested(|| {
                    walk(ctx, a, pattern, rule, method, hints, true, known)
                })?
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        own
    };
    let applies = pattern.is_empty()
        || ctx
            .host
            .instances(std::slice::from_ref(node), pattern)?
            .contains(&true);
    if applies {
        let rewritten = match ctx.host.rewrite_method(e, method, rule, &args, hints)? {
            Some(r) => r,
            None => eval_rewrite(ctx, e, rule, &args, hints)?,
        };
        if !rewritten.is_none() {
            known.insert(node.clone(), rewritten.clone());
            return Ok(rewritten);
        }
    }
    if args.is_empty() {
        return Ok(e.clone());
    }
    let rebuilt = ctx.host.rebuild(ctx.core, e, args)?;
    known.insert(node.clone(), rebuilt.clone());
    Ok(rebuilt)
}

/// `e.args` as values (the host's view for its own objects).
fn node_args(ctx: &Ctx<'_>, e: &Value, node: &Expr) -> Result<Vec<Value>> {
    Ok(match ctx.host.args_of(e)? {
        Some(a) => a,
        None => node.args().iter().cloned().map(Value::Expr).collect(),
    })
}

/// SymPy's `_eval_rewrite_as_<rule>(*args, **hints)` of the node `e`'s
/// class as the engine has it (`Basic._eval_rewrite`): Value::None where
/// there is none. Raises `NotImplementedError` where SymPy has a rule
/// bela lacks.
pub fn eval_rewrite(
    ctx: &Ctx<'_>,
    e: &Value,
    rule: &Value,
    args: &[Value],
    hints: &[(String, Value)],
) -> Result<Value> {
    let name = rule_name(ctx, rule)?;
    let Value::Expr(node) = e else {
        return Ok(Value::None);
    };
    let cls = ctx.host.type_name(e);
    let limited = match hint(hints, "limitvar") {
        Some(v) => ctx.truthy(v)? && name == "tractable",
        None => false,
    };
    if limited && (cls == "RisingFactorial" || cls == "FallingFactorial") {
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "rewriting {cls} as tractable with limitvar is not supported"
        ))));
    }
    let piecewise = match hint(hints, "piecewise") {
        Some(v) => ctx.truthy(v)?,
        None => true,
    };
    // `zeta._eval_rewrite_as_dirichlet_eta(s, a=1)`: a one-argument zeta
    // takes `a` from the hints, and is kept unless it is 1.
    if cls == "zeta"
        && name == "dirichlet_eta"
        && args.len() == 1
        && let Some(a) = hint(hints, "a")
        && !ctx.host.eq(a, &Value::int(1))?
    {
        return Ok(e.clone());
    }
    let r = rule_of(ctx, node, &name, args, piecewise)?;
    if r.is_none()
        && UNSUPPORTED
            .iter()
            .any(|(t, classes)| *t == name && classes.contains(&cls.as_str()))
    {
        return Err(NativeError::Core(Error::NotImplemented(format!(
            "rewriting {cls} in terms of {name} is not supported"
        ))));
    }
    Ok(r.map_or(Value::None, Value::Expr))
}

/// The engine's rule for node `e` in terms of `name`, applied to `args`
/// (its rewritten arguments); None where there is none or an argument is
/// not a `Basic`.
fn rule_of(
    ctx: &Ctx<'_>,
    e: &Expr,
    name: &str,
    args: &[Value],
    piecewise: bool,
) -> Result<Option<Expr>> {
    let Some(mut t) = Target::from_name(name) else {
        return Ok(None);
    };
    if let Target::Gamma { .. } = t {
        t = Target::Gamma { piecewise };
    }
    let mut xs = Vec::with_capacity(args.len());
    for a in args {
        match a {
            Value::Expr(x) => xs.push(x.clone()),
            _ => return Ok(None),
        }
    }
    Ok(ctx.core.rewrite_node(e, &xs, t)?)
}

/// `rewrite(Sum)` / `rewrite(Product)` without a pattern: each node's own
/// `_eval_rewrite_as_Sum` (or the engine's rule for its class: the
/// orthogonal polynomials' `Sum`, `factorial` and `catalan` as a
/// `Product`), a node kept as it is when its arguments did not change.
fn rewrite_sum_product(
    ctx: &Ctx<'_>,
    e: &Value,
    name: &str,
    deep: bool,
    hints: &[(String, Value)],
) -> Result<Value> {
    let Value::Expr(node) = e else {
        return Ok(e.clone());
    };
    let own = node_args(ctx, e, node)?;
    let args = if deep {
        own.iter()
            .map(|a| rewrite_sum_product(ctx, a, name, deep, hints))
            .collect::<Result<Vec<_>>>()?
    } else {
        own.clone()
    };
    let method = format!("_eval_rewrite_as_{name}");
    let rule = Value::Class(name.into());
    match ctx.host.rewrite_method(e, &method, &rule, &args, hints)? {
        Some(r) if !r.is_none() => return Ok(r),
        Some(_) => {}
        None => {
            if let Some(r) = rule_of(ctx, node, name, &args, true)? {
                return Ok(Value::Expr(r));
            }
        }
    }
    let same = args.len() == own.len()
        && args
            .iter()
            .zip(&own)
            .map(|(a, b)| ctx.host.eq(a, b))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .all(|b| b);
    if same {
        return Ok(e.clone());
    }
    ctx.host.rebuild(ctx.core, e, args)
}

pub static NATIVE_REWRITE: Op = Op::function(
    "native.rewrite",
    "sympy_bela.Expression.rewrite",
    &[
        crate::op::pos("expr", Ty::Basic),
        crate::op::pos("target", Ty::Any),
    ],
    Ty::Basic,
    |c, a| {
        let e = a.expr(c, 0)?;
        let rule = a.value(1);
        let function = c
            .host
            .builtin_function(&rule)
            .or_else(|| match &rule {
                Value::Builtin(name) => bela_core::Func::from_name(name),
                Value::Class(name) => bela_core::Func::from_name(name),
                _ => None,
            })
            .or_else(|| native_function(c, &rule));
        let Some(target) = function else {
            return Err(
                Error::Type("rewrite target must be a native function object".into()).into(),
            );
        };
        let core = c.core;
        let outcome = c.detached(|| -> bela_core::Result<std::result::Result<Expr, Expr>> {
            use bela_core::rewrite::native::rewrite;
            if let Some(value) = rewrite(core, &e, target)? {
                return Ok(Ok(value));
            }
            // Name the innermost part that fails, not the whole expression:
            // children come first in post order and rewrite on their own.
            let part = bela_core::traverse::post_order(std::slice::from_ref(&e))
                .into_iter()
                .find(|part| matches!(rewrite(core, part, target), Ok(None)))
                .unwrap_or_else(|| e.clone());
            Ok(Err(part))
        })?;
        match outcome {
            Ok(value) => Ok(Value::Expr(value)),
            Err(part) => {
                let context = if part == e {
                    String::new()
                } else {
                    format!(" (in {e})")
                };
                let message = format!(
                    "could not rewrite {part} in terms of {}{context}",
                    target.name()
                );
                Err(NativeError::raised(
                    c,
                    "sympy_bela",
                    "RewriteNotFound",
                    vec![Value::str(&message)],
                ))
            }
        }
    },
);

/// The built-in a native `Function` value names (`native.exp`), with no
/// options fixed: the engine object itself, or the operation it computes.
fn native_function(c: &Ctx<'_>, v: &Value) -> Option<bela_core::Func> {
    if let Some((op, options)) = crate::function_value::as_operation(v)
        && options.is_empty()
        && let Some(f) = bela_core::Func::from_name(crate::convention::short_name(op))
    {
        return Some(f);
    }
    match crate::function_value::reference(c, v) {
        Ok(Some(bela_core::raw::FunctionRef::Builtin(f))) => Some(f),
        _ => None,
    }
}

crate::register_ops! { NATIVE_REWRITE }

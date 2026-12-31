//! `Basic.replace(query, value, map=False, simultaneous=True, exact=None)`
//! (SymPy 1.14's `sympy/core/basic.py`).
//!
//! Step for step SymPy's method: `_sympify` of `query` and `value` (each
//! kept as given when that fails), the query forms in SymPy's order (a
//! class, a pattern, a callable) with SymPy's `TypeError`s for a value of
//! the wrong kind, `exact`'s default (more than one `Wild` in the
//! pattern), and the bottom-up walk ([`bela_core::Context::replace_walk_each`],
//! SymPy's `walk` with its `simultaneous` skip). The host is called back
//! for what only it can answer: `isinstance` of a class query (once per
//! node class), a callable query or value, `callable()`.
//!
//! A value that is not a SymPy object (a callable returning a Python
//! `int`) replaces the node as SymPy's `rec_replace` does: the parent is
//! rebuilt from its sympified form, and at the root the value itself is
//! the result. With `map`, the mapping holds the values as returned.
//!
//! [`replace`] is the reusable entry point (`MatrixBase.replace` applies
//! it to each entry).

use std::cell::RefCell;
use std::collections::HashMap;

use bela_core::order::{class_name, sympy_args};
use bela_core::{Error, Expr, Node, truthy};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static REPLACE: Op = Op::method(
    "Basic.replace",
    "sympy.core.basic.Basic.replace",
    "Basic",
    &[
        pos("self", Ty::Basic),
        pos("query", Ty::Any),
        pos("value", Ty::Any),
        opt("map", Ty::Truthy, Lit::Bool(false)),
        opt("simultaneous", Ty::Truthy, Lit::Bool(true)),
        opt("exact", Ty::Any, Lit::None),
    ],
    Ty::Any,
    kernel,
);

fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let (query, value) = (a.value(1), a.value(2));
    let simultaneous = a.truthy(ctx, 4)?;
    let (rv, mapping) = replace(ctx, &e, &query, &value, simultaneous, &a.value(5))?;
    if !a.truthy(ctx, 3)? {
        return Ok(rv);
    }
    Ok(Value::Tuple(vec![rv, Value::Dict(mapping)]))
}

/// `_sympify(v)`, or `v` itself where that raises `SympifyError`.
fn try_strict(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    if let Value::Expr(_) = v {
        return Ok(v.clone());
    }
    Ok(ctx
        .host
        .try_sympify(ctx.core, v, true)?
        .unwrap_or_else(|| v.clone()))
}

fn type_error(msg: &str) -> NativeError {
    NativeError::Core(Error::Type(msg.into()))
}

/// What a matching node becomes.
enum Replacement {
    /// `value(*expr.args)` (a class query).
    Apply(Value),
    /// `value.subs(result)` (a pattern query with an expression value).
    Subs(Expr),
    /// `value(**{str(k)[:-1]: v})` (a pattern query with a callable).
    Keywords(Value),
    /// `value(expr)` (a callable query).
    Call(Value),
}

/// The query.
enum Query {
    /// `isinstance(expr, query)`.
    Type(Value),
    /// `expr.match(query)`, with `exact`.
    Pattern(Expr, bool),
    /// `query(expr)`, true or `{}`.
    Call(Value),
}

/// `e.replace(query, value, simultaneous=simultaneous, exact=exact)`: the
/// result and the mapping `{old: new}` of the changes made (in the order
/// SymPy's dict holds them).
pub fn replace(
    ctx: &Ctx<'_>,
    e: &Expr,
    query: &Value,
    value: &Value,
    simultaneous: bool,
    exact: &Value,
) -> Result<(Value, Vec<(Value, Value)>)> {
    let query = try_strict(ctx, query)?;
    let value = try_strict(ctx, value)?;
    let (query, repl) = if ctx.host.is_type(&query) {
        if !(ctx.host.is_type(&value) || ctx.host.is_callable(&value)) {
            return Err(type_error(
                "given a type, replace() expects another type or a callable",
            ));
        }
        (Query::Type(query), Replacement::Apply(value))
    } else if let Value::Expr(p) = query {
        let exact = if exact.is_none() {
            ctx.core.replace_exact_default(&p)
        } else {
            ctx.truthy(exact)?
        };
        let repl = match value {
            Value::Expr(v) => Replacement::Subs(v),
            v if ctx.host.is_callable(&v) => Replacement::Keywords(v),
            _ => {
                return Err(type_error(
                    "given an expression, replace() expects another expression or a callable",
                ));
            }
        };
        (Query::Pattern(p, exact), repl)
    } else if ctx.host.is_callable(&query) {
        if !ctx.host.is_callable(&value) {
            return Err(type_error(
                "given a callable, replace() expects another callable",
            ));
        }
        (Query::Call(query), Replacement::Call(value))
    } else {
        return Err(type_error(
            "first argument to replace() must be a type, an expression or a callable",
        ));
    };
    Walk {
        ctx,
        query,
        repl,
        classes: HashMap::new(),
        mapping: vec![],
        last_raw: None,
    }
    .run(e, simultaneous)
}

struct Walk<'c, 'h> {
    ctx: &'c Ctx<'h>,
    query: Query,
    repl: Replacement,
    /// `isinstance` of a class query, by node class.
    classes: HashMap<String, bool>,
    mapping: Vec<(Value, Value)>,
    /// The last replacement that was not a SymPy object: its sympified
    /// form and the value itself.
    last_raw: Option<(Expr, Value)>,
}

/// `f(*args)`: a `Lambda` applied natively, anything else through the
/// adapter (a built-in function class natively too).
fn call(ctx: &Ctx<'_>, f: &Value, args: Vec<Value>) -> Result<Value> {
    if let Value::Expr(l) = f
        && bela_core::lambda::is_lambda(l)
        && let Some(xs) = args.iter().map(|v| v.as_expr().cloned()).collect()
    {
        let xs: Vec<Expr> = xs;
        return Ok(Value::Expr(ctx.core.lambda_call(l, &xs)?));
    }
    ctx.call_value(f, args)
}

impl Walk<'_, '_> {
    /// Whether every step depends on its node alone: no host callable
    /// other than a class (whose construction is cached, as SymPy's is) is
    /// called back for a match. A lambda or other function may keep state.
    fn is_pure(&self) -> bool {
        let native = |f: &Value| match f {
            Value::Function(_) | Value::Class(_) => true,
            Value::Expr(l) => bela_core::lambda::is_lambda(l),
            other => self.ctx.host.is_type(other),
        };
        match (&self.query, &self.repl) {
            (Query::Type(_), Replacement::Apply(f)) => native(f),
            (Query::Pattern(..), Replacement::Subs(_)) => true,
            _ => false,
        }
    }

    fn run(mut self, e: &Expr, simultaneous: bool) -> Result<(Value, Vec<(Value, Value)>)> {
        let pure = self.is_pure();
        let failure: RefCell<Option<NativeError>> = RefCell::new(None);
        let core = self.ctx.core;
        let mut step = |x: &Expr| {
            self.step(x).map_err(|err| {
                *failure.borrow_mut() = Some(err);
                Error::Unsupported("a replace() callback failed".into())
            })
        };
        // Host callables are called once per occurrence, as SymPy does
        // (they may keep state); otherwise walk each distinct node once.
        let r = if pure {
            core.replace_walk_shared(e, simultaneous, &mut step)
        } else {
            core.replace_walk_each(e, simultaneous, &mut step)
        };
        if let Some(err) = failure.into_inner() {
            return Err(err);
        }
        let rv = r?;
        // The root's own replacement was not a SymPy object: SymPy returns
        // it as is.
        let rv = match self.last_raw.take() {
            Some((sympified, raw)) if std::ptr::eq(sympified.node(), rv.node()) => raw,
            _ => Value::Expr(rv),
        };
        Ok((rv, self.mapping))
    }

    /// `rec_replace(x)`: the replacement of `x`, or None to keep it.
    fn step(&mut self, x: &Expr) -> Result<Option<Expr>> {
        self.last_raw = None;
        let ctx = self.ctx;
        let v = match &self.query {
            Query::Type(cls) => {
                let key = match x.node() {
                    Node::Apply(h, _) => format!("#{}", h.id()),
                    _ => class_name(x).to_string(),
                };
                let hit = match self.classes.get(&key) {
                    Some(&b) => b,
                    None => {
                        let b = ctx
                            .host
                            .instances(std::slice::from_ref(x), std::slice::from_ref(cls))?
                            .first()
                            .copied()
                            .unwrap_or(false);
                        self.classes.insert(key, b);
                        b
                    }
                };
                if !hit {
                    return Ok(None);
                }
                let Replacement::Apply(f) = &self.repl else {
                    unreachable!("a class query applies its value")
                };
                let args = sympy_args(x).into_iter().map(Value::Expr).collect();
                call(ctx, f, args)?
            }
            Query::Pattern(p, exact) => {
                let Some(result) = ctx.core.pattern_match(x, p, false)? else {
                    return Ok(None);
                };
                let complete = !*exact || result.0.iter().all(|(_, v)| truthy(v));
                match &self.repl {
                    Replacement::Subs(v) => {
                        if !complete {
                            return Ok(None);
                        }
                        Value::Expr(ctx.core.fill_template(v, p, &result.0)?)
                    }
                    Replacement::Keywords(f) => {
                        if !complete {
                            return Ok(None);
                        }
                        let mut kwargs = Vec::with_capacity(result.0.len());
                        for (k, v) in &result.0 {
                            let name = ctx.host.to_str(&Value::Expr(k.clone()))?;
                            let mut chars = name.chars();
                            chars.next_back();
                            kwargs.push((chars.as_str().to_string(), Value::Expr(v.clone())));
                        }
                        ctx.host.call_kw(f, vec![], kwargs)?
                    }
                    _ => unreachable!("a pattern query substitutes or calls"),
                }
            }
            Query::Call(q) => {
                let r = ctx.host.call(q, vec![Value::Expr(x.clone())])?;
                // `result or result == {}` (a bool, number or expression
                // is never equal to a dict).
                let hit = ctx.truthy(&r)?
                    || (!matches!(
                        r,
                        Value::Bool(_) | Value::None | Value::Int(_) | Value::Expr(_)
                    ) && ctx.host.eq(&r, &Value::Dict(vec![]))?);
                if !hit {
                    return Ok(None);
                }
                let Replacement::Call(f) = &self.repl else {
                    unreachable!("a callable query calls its value")
                };
                call(ctx, f, vec![Value::Expr(x.clone())])?
            }
        };
        self.accept(x, v)
    }

    /// `if v is not None and v != expr: mapping[expr] = v; expr = v`.
    fn accept(&mut self, x: &Expr, v: Value) -> Result<Option<Expr>> {
        let ctx = self.ctx;
        let new = match &v {
            Value::None => return Ok(None),
            Value::Expr(n) => {
                if n == x {
                    return Ok(None);
                }
                n.clone()
            }
            other => {
                let old = Value::Expr(x.clone());
                if ctx.host.eq(other, &old)? {
                    return Ok(None);
                }
                let n = ctx.sympify_expr(other)?;
                self.last_raw = Some((n.clone(), v.clone()));
                n
            }
        };
        let key = Value::Expr(x.clone());
        match self
            .mapping
            .iter_mut()
            .find(|(k, _)| matches!(k, Value::Expr(k) if k == x))
        {
            Some(entry) => entry.1 = v,
            None => self.mapping.push((key, v)),
        }
        Ok(Some(new))
    }
}

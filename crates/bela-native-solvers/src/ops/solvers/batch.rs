//! Independent solves on the existing worker pool.

use bela_core::{Compound, Context, Expr, Node, par};
use bela_solvers::prelude::SolveContext as _;

use super::{SOLVE, SOLVE_MANY, SolveFlags, SolveOutput, solve_flags, solve_output};
use crate::{Args, Ctx, Result, Value};

struct Request {
    equations: Vec<Expr>,
    bare: bool,
    symbols: Vec<Expr>,
    ordered: bool,
}

// Use the scalar parser for anything that might consult the host or need
// input flattening: strings, matrices, custom expressions, and quantities.
// Native elementary and special functions need neither.
fn arithmetic(c: &Context, value: &Value) -> Option<Expr> {
    match value {
        Value::Expr(e)
            if c.owns(e)
                && !e.needs_host()
                && !bela_core::traverse::has_node(e, |node| {
                    !matches!(
                        node.node(),
                        Node::Number(_)
                            | Node::Symbol(_)
                            | Node::Special(_)
                            | Node::Func(..)
                            | Node::Add(_)
                            | Node::Mul(_)
                            | Node::Pow(_)
                            | Node::Compound(Compound::Equality, _)
                    )
                }) =>
        {
            Some(e.clone())
        }
        Value::Int(n) => Some(c.integer(n.clone())),
        _ => None,
    }
}

fn prepare(c: &Context, args: &[Value]) -> Option<Request> {
    let (f, given_symbols) = args.split_first()?;
    let (equations, bare) = match f {
        Value::List(eqs) | Value::Tuple(eqs) => (eqs.as_slice(), false),
        one => (std::slice::from_ref(one), true),
    };
    let symbols: &[Value] = match given_symbols {
        [Value::List(items) | Value::Tuple(items)] => items,
        items => items,
    };
    let symbols = symbols
        .iter()
        .map(|s| match s {
            Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => arithmetic(c, s),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let equations = equations
        .iter()
        .map(|eq| arithmetic(c, eq))
        .collect::<Option<_>>()?;
    Some(Request {
        equations,
        bare,
        symbols,
        ordered: !given_symbols.is_empty(),
    })
}

struct Candidate(SolveOutput);

impl par::Exprs for Candidate {
    fn each_expr(&self, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
        fn assignments(sol: &[(Expr, Expr)], f: &mut dyn FnMut(&Expr) -> bool) -> bool {
            sol.iter().any(|(key, value)| f(key) || f(value))
        }
        match &self.0 {
            SolveOutput::Exprs(xs) => xs.iter().any(f),
            SolveOutput::Dicts(rows) => rows.iter().any(|sol| assignments(sol, f)),
            SolveOutput::Dict(sol) => assignments(sol, f),
            SolveOutput::Tuples(ts) => ts.iter().flatten().any(f),
            SolveOutput::Set(keys, ts) => keys.iter().any(&mut *f) || ts.iter().flatten().any(f),
            SolveOutput::Value(e) => f(e),
        }
    }
}

pub(super) fn run(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    bela_native_base::independent_calls::run(
        ctx,
        a,
        &SOLVE_MANY,
        &SOLVE,
        || {
            // The scalar path handles binding errors, custom truth conversion,
            // exclusion iterables, and the bela conditions result.
            if a.varkw.iter().any(|(name, value)| {
                matches!(name.as_str(), "f" | "bela" | "exclude")
                    || !matches!(value, Value::Bool(_) | Value::None)
            }) {
                return None;
            }
            solve_flags(ctx, &a.varkw).ok()
        },
        |args| prepare(c, args),
        |flags: &SolveFlags, requests| {
            if !requests
                .iter()
                .any(|r| par::size_at_least(&r.equations, 12))
                || !ctx
                    .host
                    .global_assumptions()
                    .is_ok_and(|facts| facts.is_empty())
            {
                return Ok(None);
            }
            bela_native_base::par::prepare_workers();
            let results = ctx.detached(|| {
                par::try_map_independent(requests, |r| {
                    c.solve_public(
                        r.equations.clone(),
                        r.bare,
                        r.symbols.clone(),
                        r.ordered,
                        flags.clone(),
                    )
                    .ok()
                    .map(Candidate)
                })
            })?;
            Ok(Some(
                results
                    .into_iter()
                    .map(|value| value.map(|candidate| candidate.map(|x| solve_output(x.0))))
                    .collect(),
            ))
        },
    )
}

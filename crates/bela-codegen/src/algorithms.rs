//! `sympy.codegen.algorithms`: Newton's method as an AST
//! (`newtons_method`) and as a function definition
//! (`newtons_method_function`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::CodegenClass as K;
use super::token::{self, Arg, CgError, CgResult, Env};
use crate::Error;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// The arguments of `newtons_method` beyond `expr` and `wrt`, with the
/// step `delta_fn(expr, wrt)` already computed (and its common
/// subexpressions, when `cse` is asked).
pub struct Newton {
    pub atol: Expr,
    /// `delta`, the symbol of the step; None for a `Dummy`.
    pub delta: Option<Expr>,
    pub rtol: Expr,
    pub debug: bool,
    pub itermax: Option<Expr>,
    pub counter: Option<Expr>,
    /// `delta_fn(expr, wrt)`.
    pub delta_expr: Expr,
    /// `cse([delta_expr.factor()])`: the replacements and the reduced step.
    pub cse: Option<(Vec<(Expr, Expr)>, Expr)>,
    pub handle_nan: Option<Expr>,
    pub bounds: Option<(Expr, Expr)>,
}

fn node(ctx: &Context, c: K, args: Vec<Expr>) -> Expr {
    ctx.codegen(c, args)
}

/// `CodeBlock(*items)`.
fn block(ctx: &Context, items: Vec<Expr>) -> Expr {
    node(ctx, K::CodeBlock, items)
}

fn assign(ctx: &Context, lhs: &Expr, rhs: &Expr) -> CgResult<Expr> {
    token::check_assignment(lhs, rhs)?;
    Ok(node(ctx, K::Assignment, vec![lhs.clone(), rhs.clone()]))
}

fn print(ctx: &Context, args: Vec<Expr>, fmt: &str) -> Expr {
    node(
        ctx,
        K::Print,
        vec![
            ctx.tuple_(args),
            ctx.codegen_string(K::QuotedString, fmt),
            ctx.none_token(),
        ],
    )
}

/// The name of a symbol.
fn name_of(e: &Expr) -> String {
    match e.node() {
        Node::Symbol(s) => s.name().to_string(),
        _ => crate::display::to_str(e),
    }
}

/// `newtons_method(expr, wrt, atol, delta, ...)`: a `CodeBlock` (in a
/// `Scope` when `delta` is a `Dummy`) iterating Newton's method.
pub fn newtons_method(
    ctx: &Context,
    _expr: &Expr,
    wrt: &Expr,
    n: Newton,
    env: &dyn Env,
) -> CgResult<Expr> {
    let scoped = n.delta.is_none();
    let delta = n
        .delta
        .clone()
        .unwrap_or_else(|| ctx.dummy(None, &[], None).expect("a dummy"));
    let name_d = if scoped {
        "delta".to_string()
    } else {
        name_of(&delta)
    };
    let mut body = vec![];
    match &n.cse {
        Some((cses, red)) => {
            for (dum, sub) in cses {
                body.push(assign(ctx, dum, sub)?);
            }
            body.push(assign(ctx, &delta, red)?);
        }
        None => body.push(assign(ctx, &delta, &n.delta_expr)?),
    }
    if let Some(h) = &n.handle_nan {
        let cond = ctx.func(Func::Isnan, std::slice::from_ref(&delta))?;
        let brk = node(ctx, K::BreakToken, vec![]);
        body.push(node(
            ctx,
            K::While,
            vec![cond, block(ctx, vec![h.clone(), brk])],
        ));
    }
    body.push(node(
        ctx,
        K::AddAugmentedAssignment,
        vec![wrt.clone(), delta.clone()],
    ));
    if let Some((lo, hi)) = &n.bounds {
        let mx = ctx.func(Func::Max, &[wrt.clone(), lo.clone()])?;
        let mn = ctx.func(Func::Min, &[mx, hi.clone()])?;
        body.push(assign(ctx, wrt, &mn)?);
    }
    if n.debug {
        let fmt = format!("{}=%12.5g {name_d}=%12.5g\\n", name_of(wrt));
        body.push(print(ctx, vec![wrt.clone(), delta.clone()], &fmt));
    }
    let abs = |x: &Expr| ctx.func(Func::Abs, std::slice::from_ref(x));
    let tol = ctx.add([n.atol.clone(), ctx.mul([n.rtol.clone(), abs(wrt)?])?])?;
    let mut req = ctx.relational(Compound::StrictGreaterThan, &abs(&delta)?, &tol)?;
    let real = ctx.codegen_predefined_type("real").expect("real");
    let var = token::new(
        ctx,
        K::Variable,
        vec![Arg::Expr(delta.clone())],
        vec![
            ("type".into(), Arg::Expr(real)),
            ("value".into(), Arg::Expr(ctx.special(Special::Infinity))),
        ],
        env,
    )?;
    let mut declars = vec![node(ctx, K::Declaration, vec![var])];
    if let Some(itermax) = &n.itermax {
        let counter = match &n.counter {
            Some(c) => c.clone(),
            None => ctx
                .dummy(None, &[(crate::assume::Fact::Integer, true)], None)
                .map_err(CgError::Core)?,
        };
        let v_counter = token::deduced(
            ctx,
            K::Variable,
            Arg::Expr(counter.clone()),
            Arg::Expr(ctx.zero()),
            None,
            true,
            env,
        )?;
        declars.push(node(ctx, K::Declaration, vec![v_counter]));
        body.push(node(
            ctx,
            K::AddAugmentedAssignment,
            vec![counter.clone(), ctx.one()],
        ));
        let lt = ctx.relational(Compound::StrictLessThan, &counter, itermax)?;
        req = ctx.and_or(true, vec![req, lt])?;
    }
    let whl = node(ctx, K::While, vec![req, block(ctx, body)]);
    let mut blck = declars;
    if n.debug {
        let fmt = format!("{}=%12.5g\\n", name_of(wrt));
        blck.push(print(ctx, vec![wrt.clone()], &fmt));
    }
    blck.push(whl);
    let b = block(ctx, blck);
    Ok(if scoped {
        node(ctx, K::Scope, vec![b])
    } else {
        b
    })
}

/// `_symbol_of(arg)`: the symbol of a declaration or variable.
fn symbol_of(e: &Expr) -> Expr {
    match super::codegen_class(e) {
        Some(K::Declaration) => e.args()[0].args()[0].clone(),
        Some(c) if c.is_variable() => e.args()[0].clone(),
        _ => e.clone(),
    }
}

/// The part of `newtons_method_function` after the algorithm is built:
/// the `FunctionDefinition` of `real` named `func_name` with the
/// parameters `params` and the algorithm `algo` (with `pointer_subs`
/// applied) followed by `Return(wrt)`.
#[allow(clippy::too_many_arguments)] // mirrors SymPy's signature
pub fn newtons_method_function(
    ctx: &Context,
    expr: &Expr,
    wrt: &Expr,
    params: Vec<Expr>,
    func_name: &str,
    attrs: Arg,
    algo: Expr,
    env: &dyn Env,
) -> CgResult<Expr> {
    let algo = if super::codegen_class(&algo) == Some(K::Scope) {
        algo.args()[0].clone()
    } else {
        algo
    };
    let known: Vec<Expr> = params.iter().map(symbol_of).collect();
    let mut missing: Vec<Expr> = ctx
        .free_symbols(expr)
        .into_iter()
        .filter(|s| !known.contains(s))
        .collect();
    if !missing.is_empty() {
        missing.sort_by_cached_key(crate::order::sort_key);
        let names: Vec<String> = missing.iter().map(crate::display::to_str).collect();
        return Err(CgError::Core(Error::InvalidArgument(format!(
            "Missing symbols in params: {}",
            names.join(", ")
        ))));
    }
    let real = ctx.codegen_predefined_type("real").expect("real");
    let mut declars = vec![];
    for p in &params {
        declars.push(token::new(
            ctx,
            K::Variable,
            vec![Arg::Expr(p.clone()), Arg::Expr(real.clone())],
            vec![],
            env,
        )?);
    }
    let ret = node(ctx, K::Return, vec![wrt.clone()]);
    let body = block(ctx, vec![algo, ret]);
    token::new(
        ctx,
        K::FunctionDefinition,
        vec![
            Arg::Expr(real),
            Arg::Str(func_name.to_string()),
            Arg::Seq(declars.into_iter().map(Arg::Expr).collect()),
            Arg::Expr(body),
        ],
        vec![("attrs".into(), attrs)],
        env,
    )
}

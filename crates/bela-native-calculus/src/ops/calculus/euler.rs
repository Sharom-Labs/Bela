//! `euler_equations` (`sympy.calculus.euler`), `is_convex`
//! (`sympy.calculus.util`) and `residue` (`sympy.series.residues`).
use bela_matrix::prelude::DefiniteContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use bela_core::{Compound, Error, Expr, Node};
use bela_matrix::Definiteness;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::value::Value;

pub static EULER_EQUATIONS: Op = Op::function(
    "euler_equations",
    "sympy.calculus.euler.euler_equations",
    &[
        pos("L", Ty::Expr),
        opt("funcs", Ty::Any, Lit::EmptyTuple),
        opt("vars", Ty::Any, Lit::EmptyTuple),
    ],
    Ty::Any,
    euler_equations,
);
pub static IS_CONVEX: Op = Op::function(
    "is_convex",
    "sympy.calculus.util.is_convex",
    &[
        pos("f", Ty::Basic),
        varargs("syms", Ty::Expr),
        kwonly("domain", Ty::Basic, Lit::Name("Reals")),
    ],
    Ty::Any,
    is_convex,
);
pub static RESIDUE: Op = Op::function(
    "residue",
    "sympy.series.residues.residue",
    &[
        pos("expr", Ty::Expr),
        pos("x", Ty::Expr),
        pos("x0", Ty::Expr),
    ],
    Ty::Expr,
    residue,
);

/// SymPy's `iterable(v)` items (strings, dicts and non-iterable values:
/// None).
fn iterable_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::Tuple(xs) | Value::List(xs) => Some(xs.clone()),
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, items) => {
                Some(items.iter().cloned().map(Value::Expr).collect())
            }
            _ => None,
        },
        Value::Foreign(_) => ctx.host.iter_items(v, false)?,
        _ => None,
    })
}

/// `f.args` (the host's, for a function application whose class carries
/// its arguments).
fn args_of(ctx: &Ctx<'_>, f: &Expr) -> Result<Vec<Expr>> {
    match ctx.host.args_of(&Value::Expr(f.clone()))? {
        Some(xs) => xs.iter().map(|x| ctx.convert(x)).collect(),
        None => Ok(bela_core::order::sympy_args(f)),
    }
}

/// An applied function (`isinstance(f, Function)`).
fn is_function(v: &Value) -> bool {
    matches!(v, Value::Expr(e) if matches!(e.node(), Node::Func(..) | Node::Apply(..)))
}

fn euler_equations(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let l = a.value(0);
    let (funcs, vars) = (a.value(1), a.value(2));
    let mut funcs = iterable_items(ctx, &funcs)?.unwrap_or_else(|| vec![funcs.clone()]);
    let inferred = funcs.is_empty();
    if inferred {
        funcs = match ctx.host.function_atoms(&l)? {
            Some(fs) => fs,
            None => {
                let e = ctx.sympify_expr(&l)?;
                bela_core::traverse::post_order(std::slice::from_ref(&e))
                    .into_iter()
                    .filter(|n| match n.node() {
                        Node::Func(..) | Node::Apply(..) => true,
                        // `exp(x)`, a Function in SymPy.
                        Node::Pow([b, _]) => {
                            matches!(b.node(), Node::Special(bela_core::Special::E))
                        }
                        _ => false,
                    })
                    .map(Value::Expr)
                    .collect()
            }
        };
    } else {
        for f in &funcs {
            if !is_function(f) {
                return Err(NativeError::Core(Error::Type(format!(
                    "Function expected, got: {}",
                    ctx.host.to_str(f)?
                ))));
            }
        }
    }
    let mut funcs = funcs
        .iter()
        .map(|f| ctx.convert(f))
        .collect::<Result<Vec<Expr>>>()?;
    if inferred {
        // `tuple(L.atoms(Function))`: a set, whose order SymPy leaves to
        // the hashes (and so to `PYTHONHASHSEED`); one canonical order for
        // both adapters.
        funcs.sort_by(bela_core::order::compare);
        funcs.dedup();
    }
    let vars = match iterable_items(ctx, &vars)? {
        Some(vs) => vs,
        None => vec![vars],
    };
    let vars: Vec<Expr> = if vars.is_empty() {
        match funcs.first() {
            Some(f) => args_of(ctx, f)?,
            None => {
                return Err(NativeError::Core(Error::Index(
                    "tuple index out of range".into(),
                )));
            }
        }
    } else {
        vars.iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<_>>()?
    };
    let shown = |vs: &[Expr]| {
        ctx.host
            .to_str(&Value::Tuple(vs.iter().cloned().map(Value::Expr).collect()))
    };
    if !vars.iter().all(|v| matches!(v.node(), Node::Symbol(_))) {
        // `'... got %s' % vars`: the tuple is the format's arguments.
        return Err(NativeError::Core(Error::Type(match vars.as_slice() {
            [v] => format!(
                "Variables are not symbols, got {}",
                ctx.host.to_str(&Value::Expr(v.clone()))?
            ),
            _ => "not all arguments converted during string formatting".into(),
        })));
    }
    for f in &funcs {
        if args_of(ctx, f)? != vars {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "Variables {} do not match args: {}",
                shown(&vars)?,
                ctx.host.to_str(&Value::Expr(f.clone()))?
            ))));
        }
    }
    let l = ctx.sympify_expr(&l)?;
    let c = ctx.core;
    let eqs = ctx.detached(|| c.euler_equations(&l, &funcs, &vars))?;
    Ok(Value::List(eqs.into_iter().map(Value::Expr).collect()))
}

/// `is_convex(f, *syms, domain=S.Reals)`: by the Hessian's positive
/// semidefiniteness for several variables.
fn is_convex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    if a.varargs.len() > 1 {
        let f = ctx.sympify_expr(&a.value(0))?;
        let syms = a
            .varargs
            .iter()
            .map(|s| ctx.sympify_expr(s))
            .collect::<Result<Vec<_>>>()?;
        let h = c.matrix_hessian(&f, &syms, &[])?;
        let r = c.matrix_definiteness(&h, Definiteness::PositiveSemidefinite)?;
        return Ok(r.map_or(Value::None, Value::Bool));
    }
    let f = a.basic(ctx, 0)?;
    let Some(var) = a.varargs.first() else {
        return Err(NativeError::Core(Error::Index(
            "tuple index out of range".into(),
        )));
    };
    let var = ctx.sympify_expr(var)?;
    let domain = match a.value(2) {
        Value::Builtin("Reals") => c.set_singleton(Compound::Reals),
        d => ctx.convert(&d)?,
    };
    Ok(Value::Bool(
        ctx.detached(|| c.is_convex(&f, &var, &domain))?,
    ))
}

fn residue(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, x, x0) = (a.expr(ctx, 0)?, a.expr(ctx, 1)?, a.expr(ctx, 2)?);
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.residue(&e, &x, &x0))?))
}

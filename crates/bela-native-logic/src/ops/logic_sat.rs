//! `satisfiable` and the solvers' entry points (`dpll2.dpll_satisfiable`,
//! `dpll.dpll_satisfiable`), with SymPy's models in SymPy's order.
//!
//! dpll2's model (and with `all_models` the order of the models and of
//! each model's keys) follows `EncodedCNF`'s numbering, which follows the
//! iteration order of SymPy's sets of frozensets of `Literal`s: the engine
//! replays `CNF.from_prop` over CPython's set tables
//! (`bela_logic::sat::encoded`) with the host's string hash, so
//! Python's order follows the process's `PYTHONHASHSEED` exactly as
//! SymPy's does. Natively (C) there is no Python string hash: the order is
//! SymPy's under `PYTHONHASHSEED=0` (`with_fixed_string_hash`).
use bela_logic::prelude::CnfContext as _;
use bela_logic::prelude::SatDpllExprContext as _;
use bela_logic::prelude::SatEncodedContext as _;
#[allow(unused_imports)]
use bela_logic::prelude::*;

use std::sync::{Arc, Mutex};

use bela_core::python_hash::with_fixed_string_hash;
use bela_core::{Error, Expr};
use bela_logic::lra::LraError;
use bela_logic::sat::dpll2::SatSolver;
use bela_logic::sat::encoded::EncodedReplay;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// The encoding of `prop` (`EncodedCNF().add_prop(prop)`): SymPy's
/// numbering when every literal has a known Python hash, else the
/// literals in sorted order (bela's earlier, hash-free numbering).
pub fn encode(ctx: &Ctx<'_>, prop: &Expr) -> Result<EncodedReplay> {
    let core = ctx.core;
    let replay = with_fixed_string_hash(|| core.encoded_cnf_replay(prop))?;
    if let Ok(enc) = replay {
        return Ok(enc);
    }
    let (symbols, data) = core.cnf_clauses(prop)?;
    Ok(EncodedReplay { symbols, data })
}

/// An `EncodedCNF` object of the host (`data`, `symbols` attributes).
fn host_encoded(ctx: &Ctx<'_>, v: &Value) -> Result<Option<EncodedReplay>> {
    // EncodedCNF is also a mutable native instance when reached through C.
    // Read its public state just as for the runtime-backed view.
    if matches!(v, Value::Shared(_)) && crate::object::instance::of(v).is_some() {
        use crate::object::{attr, iter};
        if attr::has(ctx, v, "data")?
            && attr::has(ctx, v, "symbols")?
            && attr::has(ctx, v, "encoding")?
        {
            let mut data = vec![];
            for clause in iter::items(ctx, &attr::get(ctx, v, "data")?)? {
                let mut lits = vec![];
                for literal in iter::items(ctx, &clause)? {
                    lits.push(ctx.host.int(&literal)?.to_i64().ok_or_else(|| {
                        NativeError::Core(Error::Overflow("a literal past 64 bits".into()))
                    })?);
                }
                data.push(lits);
            }
            let symbols = iter::items(ctx, &attr::get(ctx, v, "symbols")?)?
                .iter()
                .map(|symbol| ctx.basic(symbol))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(EncodedReplay { symbols, data }));
        }
    }
    if !matches!(v, Value::Foreign(_)) || !ctx.host.has_attr(v, "data") {
        return Ok(None);
    }
    if !ctx.host.has_attr(v, "symbols") || !ctx.host.has_attr(v, "encoding") {
        return Ok(None);
    }
    let items = |x: &Value| -> Result<Vec<Value>> {
        match x {
            Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Ok(xs.clone()),
            _ => Ok(ctx.host.iter_items(x, false)?.unwrap_or_default()),
        }
    };
    let mut data = vec![];
    for clause in items(&ctx.host.get_method(v, "data")?)? {
        let mut lits = vec![];
        for l in items(&clause)? {
            lits.push(ctx.host.int(&l)?.to_i64().ok_or_else(|| {
                NativeError::Core(Error::Overflow("a literal past 64 bits".into()))
            })?);
        }
        data.push(lits);
    }
    let symbols = items(&ctx.host.get_method(v, "symbols")?)?
        .iter()
        .map(|s| ctx.basic(s))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(EncodedReplay { symbols, data }))
}

fn model_value(symbols: &[Expr], lits: &[i64]) -> Value {
    if lits.is_empty() {
        // The empty satisfying assignment (a formula with no clauses) is
        // boxed as `{True: True}` (SymPy #30715, adopted).
        return Value::Dict(vec![(Value::Bool(true), Value::Bool(true))]);
    }
    Value::Dict(
        lits.iter()
            .map(|&l| {
                (
                    Value::Expr(symbols[l.unsigned_abs() as usize - 1].clone()),
                    Value::Bool(l > 0),
                )
            })
            .collect(),
    )
}

/// `_all_models(models)`: the models, or `False` alone when there are none.
fn all_models(symbols: Vec<Expr>, solver: Option<SatSolver>) -> Value {
    let solver = Arc::new(Mutex::new(solver));
    let mut any = false;
    let mut done = false;
    Value::iter(move || {
        if done {
            return Ok(None);
        }
        let next = solver
            .lock()
            .expect("solver lock")
            .as_mut()
            .and_then(SatSolver::next_model);
        match next {
            Some(lits) => {
                any = true;
                Ok(Some(model_value(&symbols, &lits)))
            }
            None => {
                done = true;
                Ok((!any).then_some(Value::Bool(false)))
            }
        }
    })
}

/// dpll2's `dpll_satisfiable(expr, all_models, use_lra_theory)`.
pub fn dpll2(ctx: &Ctx<'_>, expr: &Value, all: bool, lra: bool) -> Result<Value> {
    let public_encoded = host_encoded(ctx, expr)?;
    let from_public_state = public_encoded.is_some();
    let enc = match public_encoded {
        Some(enc) => enc,
        None => {
            let e = ctx.sympify_expr(expr)?;
            encode(ctx, &e)?
        }
    };
    // The public encoded-state path distinguishes an empty clause from
    // False's singleton {0}. The latter short-circuits before solver setup;
    // otherwise the source indexes an empty clause during initialization.
    if from_public_state
        && enc.data.iter().any(Vec::is_empty)
        && !enc.data.iter().any(|clause| clause.as_slice() == [0])
    {
        return Err(Error::Index("list index out of range".into()).into());
    }
    if enc.has_false_clause() {
        return Ok(if all {
            all_models(vec![], None)
        } else {
            Value::Bool(false)
        });
    }
    let EncodedReplay { symbols, mut data } = enc;
    let n = symbols.len();
    let theory: Option<Box<dyn bela_logic::sat::dpll2::Theory + Send + Sync>> = if lra {
        let items: Vec<(Expr, i64)> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i as i64 + 1))
            .collect();
        let core = ctx.core;
        match core.lra_from_encoded(&items) {
            Ok(p) => {
                data.extend(p.conflicts);
                Some(Box::new(p.solver))
            }
            Err(LraError::Unhandled(m)) => return Err(NativeError::Core(Error::LraUnhandled(m))),
            Err(LraError::Other(e)) => return Err(e.into()),
        }
    } else {
        None
    };
    let mut solver = SatSolver::new(data, n, theory);
    if all {
        return Ok(all_models(symbols, Some(solver)));
    }
    let first = ctx.detached_value(|| solver.next_model())?;
    Ok(match first {
        Some(lits) => model_value(&symbols, &lits),
        None => Value::Bool(false),
    })
}

/// dpll's `dpll_satisfiable(expr)`.
fn dpll(ctx: &Ctx<'_>, expr: &Value) -> Result<Value> {
    let e = ctx.sympify_expr(expr)?;
    let core = ctx.core;
    Ok(match ctx.detached(|| core.dpll_satisfiable(&e))? {
        Some(m) => Value::Dict(
            m.into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Bool(v)))
                .collect(),
        ),
        None => Value::Bool(false),
    })
}

/// `algorithm` as SymPy compares it: `Some(None)` for None, the text of a
/// string, `None` for another object (equal to no name).
fn algorithm_name(ctx: &Ctx<'_>, v: &Value) -> Option<Option<String>> {
    match v {
        Value::None => Some(None),
        Value::Str(s) => Some(Some(s.to_string())),
        _ => ctx.host.str_arg(v).map(Some),
    }
}

pub static SATISFIABLE: Op = Op::function(
    "satisfiable",
    "sympy.logic.inference.satisfiable",
    &[
        pos("expr", Ty::Any),
        opt("algorithm", Ty::Any, Lit::None),
        opt("all_models", Ty::Any, Lit::Bool(false)),
        opt("minimal", Ty::Any, Lit::Bool(false)),
        opt("use_lra_theory", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let given = a.value(1);
        let lra = ctx.truthy(&a.value(4))?;
        // `algorithm` as SymPy compares it: a string, None, or another
        // object equal to neither.
        let name = algorithm_name(ctx, &given);
        let mut algorithm = name.as_ref().map(|n| n.as_deref());
        if lra {
            if !matches!(algorithm, Some(None | Some("dpll2"))) {
                return Err(NativeError::Core(Error::InvalidArgument(format!(
                    "Currently only dpll2 can handle using lra theory. {} is not handled.",
                    ctx.host.to_str(&given)?
                ))));
            }
            algorithm = Some(Some("dpll2"));
        }
        // SymPy's optional back ends (pycosat, pysat, z3) are absent:
        // dpll2 stands in, as SymPy falls back when the module is missing.
        match algorithm {
            Some(Some("pycosat")) => Err(NativeError::Core(Error::Import(
                "pycosat module is not present".into(),
            ))),
            Some(None | Some("dpll2" | "minisat22" | "z3")) => {
                dpll2(ctx, &a.value(0), ctx.truthy(&a.value(2))?, lra)
            }
            Some(Some("dpll")) => dpll(ctx, &a.value(0)),
            _ => Err(NativeError::Core(Error::NotImplemented(String::new()))),
        }
    },
);

pub static DPLL2_SATISFIABLE: Op = Op::function(
    "dpll2.dpll_satisfiable",
    "sympy.logic.algorithms.dpll2.dpll_satisfiable",
    &[
        pos("expr", Ty::Any),
        opt("all_models", Ty::Any, Lit::Bool(false)),
        opt("use_lra_theory", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let all = ctx.truthy(&a.value(1))?;
        let lra = ctx.truthy(&a.value(2))?;
        dpll2(ctx, &a.value(0), all, lra)
    },
);

pub static DPLL_SATISFIABLE: Op = Op::function(
    "dpll.dpll_satisfiable",
    "sympy.logic.algorithms.dpll.dpll_satisfiable",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| dpll(ctx, &a.value(0)),
);

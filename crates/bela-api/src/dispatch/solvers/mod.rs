//! `sympy.solvers` by name beyond `solve`, `solveset`, `linsolve`,
//! `nonlinsolve`, `rsolve`, `dsolve` and `nsolve`: `checksol`,
//! and `diophantine`.
//!
//! A Python `set` result is a `FiniteSet`; `None` is `Ok(None)`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_solvers::prelude::ChecksolContext as _;
use bela_solvers::prelude::DiophantineDriverContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::{Kwargs, arity, is_tuple, items};
use bela_solvers::checksol::CheckOpts;

/// The names of this module, sorted.
pub(crate) const NAMES: &[&str] = &[
    "checksol",
    "diophantine",
];

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Option<Expr>>> {
    Ok(Some(Some(match name {
        "checksol" => return Ok(Some(checksol(c, args, kw)?)),
        "diophantine" => {
            arity(name, args, 1, 4)?;
            let param = match args.get(1) {
                Some(p) => p.clone(),
                None => match kw.opt_expr("param") {
                    Some(p) => p,
                    None => c.symbol_with("t", &[(Fact::Integer, true)])?,
                },
            };
            let syms = args.get(2).cloned().or_else(|| kw.opt_expr("syms"));
            if let Some(s) = &syms
                && !is_tuple(s)
            {
                return Err(Error::Type(
                    "syms should be given as a sequence, e.g. a list".into(),
                ));
            }
            let permute = match args.get(3) {
                Some(p) => truthy(p),
                None => kw.bool("permute", false)?,
            };
            let syms = syms.map(|s| items(&s));
            let sols = c.diophantine(&args[0], Some(&param), syms.as_deref(), permute)?;
            let ts = sols
                .iter()
                .map(|t| c.tuple(t))
                .collect::<Result<Vec<_>>>()?;
            c.finite_set(ts, true)?
        }
        _ => return Ok(None),
    })))
}

/// Python's truth of a flag given positionally.
fn truthy(e: &Expr) -> bool {
    !(e.is_zero() || matches!(e.node(), Node::Special(crate::Special::False)))
}

/// `checksol(f, symbol, sol)` or `checksol(f, {symbol: sol})` (a `Tuple`
/// of pairs), with the flags `minimal`, `numerical`, `simplify` and
/// `force`; `f` may be a `Tuple` of expressions (all must check).
fn checksol(c: &Context, args: &[Expr], kw: &mut Kwargs<'_>) -> Result<Option<Expr>> {
    arity("checksol", args, 2, 3)?;
    let pairs = match args.get(2) {
        Some(sol) => vec![(args[1].clone(), sol.clone())],
        None if is_tuple(&args[1]) => items(&args[1])
            .iter()
            .map(|p| match items(p).as_slice() {
                [k, v] if is_tuple(p) => Ok((k.clone(), v.clone())),
                _ => Err(Error::Type(format!(
                    "expected (symbol, value) pairs, got {p}"
                ))),
            })
            .collect::<Result<Vec<_>>>()?,
        None => {
            return Err(Error::InvalidArgument(format!(
                "Expecting (sym, val) or ({{sym: val}}, None) but got ({}, None)",
                args[1]
            )));
        }
    };
    let mut o = CheckOpts::default();
    o.minimal = kw.bool("minimal", o.minimal)?;
    o.numerical = kw.bool("numerical", o.numerical)?;
    o.simplify = kw.bool("simplify", o.simplify)?;
    o.force = kw.bool("force", o.force)?;
    let fs = if is_tuple(&args[0]) {
        let fs = items(&args[0]);
        if fs.is_empty() {
            return Err(Error::InvalidArgument("no functions to check".into()));
        }
        fs
    } else {
        vec![args[0].clone()]
    };
    // `fuzzy_and` over the expressions, stopping at the first False.
    let mut rv = Some(true);
    for f in &fs {
        match c.checksol(f, &pairs, o)? {
            Some(false) => {
                rv = Some(false);
                break;
            }
            None => rv = None,
            Some(true) => {}
        }
    }
    Ok(rv.map(|b| c.boolean(b)))
}

pub(crate) mod ode;

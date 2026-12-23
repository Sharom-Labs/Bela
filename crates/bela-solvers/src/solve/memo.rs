//! `solve`'s answers, remembered: `dsolve`, `checkodesol` and the tests
//! that check each hint solve the same equations again and again.
//!
//! An answer with a `Dummy` the arguments don't have isn't stored: SymPy
//! makes a new one on each call.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{SolveFlags, SolveOutput};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// The flags of a top-level `solve` call, besides `exclude` (which is part
/// of the key expression): every one changes what `solve` returns.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct FlagsKey {
    bare_f: bool,
    ordered_symbols: bool,
    bools: [bool; 18],
    simplify: Option<bool>,
    rational: Option<bool>,
    quick: Option<bool>,
    force: Option<bool>,
}

thread_local! {
    pub(super) static SOLVE: crate::build::memo::Memo<FlagsKey, Result<SolveOutput>> =
        Default::default();
}

/// Empty the `solve` memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&SOLVE);
}

/// The memo key of `solve(f, *symbols, **flags)`: `Tuple(Tuple(*f),
/// Tuple(*symbols), Tuple(*exclude))` and the other flags, or `None` for
/// the internal calls that share state with their caller.
pub(super) fn key(
    c: &Context,
    f: &[Expr],
    bare_f: bool,
    symbols: &[Expr],
    ordered_symbols: bool,
    flags: &SolveFlags,
) -> Option<(Expr, FlagsKey)> {
    if flags.tsolve_saw.is_some()
        || flags.denominators.is_some()
        || !flags.affine_assumptions.is_empty()
    {
        return None;
    }
    let all = f.iter().chain(symbols).chain(&flags.exclude);
    if c.check_all(all).is_err() {
        return None;
    }
    let e = c.tuple_(vec![
        c.tuple_(f.to_vec()),
        c.tuple_(symbols.to_vec()),
        c.tuple_(flags.exclude.clone()),
    ]);
    let k = FlagsKey {
        bare_f,
        ordered_symbols,
        bools: [
            flags.dict,
            flags.set,
            flags.check,
            flags.implicit,
            flags.manual,
            flags.particular,
            flags.minimal,
            flags.numerical,
            flags.cubics,
            flags.quartics,
            flags.quintics,
            flags.incomplete,
            flags.unrad,
            flags.tsolve,
            flags.split,
            flags.bivariate,
            flags.generic_affine,
            flags.any_branch,
        ],
        simplify: flags.simplify,
        rational: flags.rational,
        quick: flags.quick,
        force: flags.force,
    };
    Some((e, k))
}

fn exprs(o: &SolveOutput) -> Vec<Expr> {
    match o {
        SolveOutput::Exprs(v) => v.clone(),
        SolveOutput::Dicts(ds) => ds
            .iter()
            .flatten()
            .flat_map(|(k, v)| [k.clone(), v.clone()])
            .collect(),
        SolveOutput::Dict(d) => d.iter().flat_map(|(k, v)| [k.clone(), v.clone()]).collect(),
        SolveOutput::Tuples(ts) => ts.iter().flatten().cloned().collect(),
        SolveOutput::Set(s, ts) => s.iter().chain(ts.iter().flatten()).cloned().collect(),
        SolveOutput::Value(e) => vec![e.clone()],
    }
}

/// Cache small answers that contain no `Dummy` absent from the key. A
/// Cartesian-product answer may have millions of cells despite its small
/// input. Do not copy it into the memo (or allocate a flat copy to walk it).
pub(super) fn cacheable_answer(key: &Expr, r: &Result<SolveOutput>) -> bool {
    const MAX_CELLS: usize = 8192;
    fn fits(mut rows: impl ExactSizeIterator<Item = usize>, columns: usize) -> bool {
        rows.len() <= MAX_CELLS
            && MAX_CELLS
                .checked_sub(columns)
                .is_some_and(|remaining| rows.try_fold(remaining, usize::checked_sub).is_some())
    }
    let Ok(o) = r else { return true };
    let small = match o {
        SolveOutput::Exprs(v) => v.len() <= MAX_CELLS,
        SolveOutput::Dict(d) => d.len() <= MAX_CELLS / 2,
        SolveOutput::Dicts(ds) => fits(ds.iter().map(|d| 2 * d.len()), 0),
        SolveOutput::Tuples(ts) => fits(ts.iter().map(Vec::len), 0),
        SolveOutput::Set(keys, ts) => fits(ts.iter().map(Vec::len), keys.len()),
        SolveOutput::Value(_) => true,
    };
    small && !crate::util::has_new_dummies(key, &exprs(o))
}

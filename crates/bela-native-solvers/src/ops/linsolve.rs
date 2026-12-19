//! `linsolve(system, *symbols)` (`sympy.solvers.solveset.linsolve`): the
//! reading of SymPy's input forms (a list of equations with symbols, an
//! augmented matrix, an `(A, b)` pair, a generator of symbols, no symbols)
//! over the engine's `linsolve_eqs`.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use bela_core::error_text::filldedent;
use bela_core::{Compound, Error, Expr};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

pub static LINSOLVE: Op = Op::function(
    "linsolve",
    "sympy.solvers.solveset.linsolve",
    &[pos("system", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    linsolve,
);

fn value_error(m: &str) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

const DUPLICATE: &str = "duplicate symbols given";

/// `isinstance(v, MatrixBase)`.
fn is_matrix(ctx: &Ctx<'_>, v: &Value) -> bool {
    matrix_owner::get(&(v)).is_some() || ctx.host.is_explicit_matrix(v)
}

/// `hasattr(v, '__iter__')` (a matrix iterates without one).
fn has_iter(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::List(_) | Value::Tuple(_) | Value::Set(_) | Value::Dict(_) | Value::Iter(_) => true,
        Value::Str(_) => true,
        Value::Expr(e) => matches!(
            e.node(),
            bela_core::Node::Compound(Compound::Tuple | Compound::FiniteSet, _)
        ),
        Value::Foreign(_) => ctx.host.has_attr(v, "__iter__"),
        _ => false,
    }
}

/// The items of a sequence argument (`system[i]` and `len(system)`).
fn sequence(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => match ctx.host.iter_items(v, true)? {
            Some(xs) => Ok(xs),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not subscriptable",
                ctx.host.type_name(v)
            )))),
        },
    }
}

/// The items of an iterable (`list(v)`, `set(v)`).
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Ok(xs.clone()),
        _ => match ctx.host.iter_items(v, false)? {
            Some(xs) => Ok(xs),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))),
        },
    }
}

/// `len(set(xs)) != len(xs)`: like a set, only elements of equal hash are
/// compared (identity, then `==`). Unhashable elements fall back to
/// comparing every pair.
fn has_duplicates(ctx: &Ctx<'_>, xs: &[Value]) -> Result<bool> {
    let mut buckets: std::collections::HashMap<i64, Vec<usize>> = Default::default();
    for (i, a) in xs.iter().enumerate() {
        let Ok(h) = ctx.host.hash_value(a) else {
            return has_duplicates_pairwise(ctx, xs);
        };
        let bucket = buckets.entry(h).or_default();
        for &j in bucket.iter() {
            if ctx.host.same_object(&xs[j], a) || ctx.host.eq(&xs[j], a)? {
                return Ok(true);
            }
        }
        bucket.push(i);
    }
    Ok(false)
}

fn has_duplicates_pairwise(ctx: &Ctx<'_>, xs: &[Value]) -> Result<bool> {
    for (i, a) in xs.iter().enumerate() {
        for b in &xs[..i] {
            if ctx.host.eq(a, b)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `_linsolve` of the engine, its nonlinear `ValueError` as SymPy's
/// `NonlinearError`.
fn lin_solve(ctx: &Ctx<'_>, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
    match ctx.core.linsolve_eqs(eqs, syms) {
        Err(Error::InvalidArgument(m)) if m.trim_start_matches('\n').starts_with("nonlinear") => {
            Err(NativeError::Core(Error::InvalidArgument(format!(
                "{}{m}",
                bela_solvers::NONLINEAR_ERROR
            ))))
        }
        r => Ok(r?),
    }
}

/// The matrix form's `eqs, ring = sympy_eqs_to_ring(eqs, symbols)` and
/// `solve_lin_sys(eqs, ring, _raw=False)` (not `_linsolve`, which the
/// equation-list form uses: they differ where an infinity is a coefficient,
/// `linsolve(Matrix([[zoo, 1, 2], [0, 1, 0]]), [x, y])` is `{(0, 0)}`).
fn ring_solve(ctx: &Ctx<'_>, eqs: Vec<Expr>, syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
    use crate::ops::polys::linear_systems::{SOLVE_LIN_SYS, SYMPY_EQS_TO_RING};
    let list = |xs: &[Expr]| Value::List(xs.iter().cloned().map(Value::Expr).collect());
    let bound = crate::bind(
        &SYMPY_EQS_TO_RING,
        vec![list(&eqs), list(syms)],
        Vec::<(&str, Value)>::new(),
    )?;
    let Value::Tuple(pair) = SYMPY_EQS_TO_RING.run(ctx, &bound)? else {
        unreachable!("sympy_eqs_to_ring returns a pair")
    };
    let bound = crate::bind(&SOLVE_LIN_SYS, pair, vec![("_raw", Value::Bool(false))])?;
    let Value::Dict(sol) = SOLVE_LIN_SYS.run(ctx, &bound)? else {
        return Ok(None);
    };
    let mut out = Vec::with_capacity(syms.len());
    for s in syms {
        let mut v = s.clone();
        for (k, val) in &sol {
            if matches!(k, Value::Expr(k) if k == s) {
                v = ctx.sympify_expr(val)?;
            }
        }
        out.push(v);
    }
    Ok(Some(out))
}

fn solution_set(ctx: &Ctx<'_>, sol: Option<Vec<Expr>>) -> Result<Expr> {
    let c = ctx.core;
    match sol {
        None => Ok(c.set_singleton(Compound::EmptySet)),
        Some(xs) => Ok(c.finite_set(vec![c.tuple(&xs)?], true)?),
    }
}

/// `_uniquely_named_symbol('tau', (A, b), ...)`'s name: `tau`, numbered
/// past the names (without trailing digits) of the free symbols.
fn tau_name(ctx: &Ctx<'_>, exprs: &[Expr]) -> String {
    let mut names = std::collections::HashSet::new();
    for e in exprs {
        for s in ctx.core.free_symbols(e) {
            let text = bela_core::display::to_str(&s);
            names.insert(
                text.trim_end_matches(|c: char| c.is_ascii_digit())
                    .to_string(),
            );
        }
    }
    let mut name = "tau".to_string();
    while names.contains(&name) {
        let head = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let digits = &name[head.len()..];
        let n: i64 = if digits.is_empty() {
            -1
        } else {
            digits.parse().unwrap_or(-1)
        };
        name = format!("{head}{}", n + 1);
    }
    name
}

/// `linsolve(system, *symbols)`: the solution of a linear system as a
/// `FiniteSet` of one tuple (free symbols as parameters), or `EmptySet`.
fn linsolve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    let system = a.value(0);
    if !ctx.truthy(&system)? {
        return Ok(Value::Expr(c.set_singleton(Compound::EmptySet)));
    }
    // `symbols = symbols[0]` for one iterable (not a matrix).
    let mut symbols_arg = Value::Tuple(a.varargs.clone());
    if let Some(s0) = a.varargs.first()
        && has_iter(ctx, s0)
        && !is_matrix(ctx, s0)
    {
        symbols_arg = s0.clone();
    }
    let sym_gen = matches!(symbols_arg, Value::Iter(_)) || ctx.host.is_generator(&symbols_arg);
    let symbols_nonempty = |v: &Value| -> Result<bool> {
        if sym_gen {
            return Ok(true);
        }
        ctx.truthy(v)
    };
    let mut pair: Option<(bela_core::matrix_data::Matrix, Vec<Expr>)> = None;
    if has_iter(ctx, &system) && !is_matrix(ctx, &system) {
        let xs = sequence(ctx, &system)?;
        if xs.len() == 2 && is_matrix(ctx, &xs[0]) {
            let am = ctx.host.matrix(&xs[0])?;
            let b = if is_matrix(ctx, &xs[1]) {
                ctx.host.matrix(&xs[1])?.data
            } else {
                items(ctx, &xs[1])?
                    .iter()
                    .map(|x| ctx.sympify_expr(x))
                    .collect::<Result<_>>()?
            };
            pair = Some((am, b));
        }
        let Some(x0) = xs.first() else {
            return Err(NativeError::Core(Error::Index(
                "list index out of range".into(),
            )));
        };
        if !is_matrix(ctx, x0) {
            if sym_gen || !symbols_nonempty(&symbols_arg)? {
                return Err(value_error(&filldedent(
                    "When passing a system of equations, the explicit symbols for which a \
                     solution is being sought must be given as a sequence, too.",
                )));
            }
            let symbols = items(ctx, &symbols_arg)?;
            if has_duplicates(ctx, &symbols)? {
                return Err(value_error(DUPLICATE));
            }
            let eqs = items(ctx, &system)?
                .iter()
                .map(|e| ctx.sympify_expr(e))
                .collect::<Result<Vec<_>>>()?;
            let syms = symbols
                .iter()
                .map(|s| ctx.sympify_expr(s))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(solution_set(
                ctx,
                lin_solve(ctx, &eqs, &syms)?,
            )?));
        }
    } else if is_matrix(ctx, &system) {
        let symbols_matrix = !sym_gen
            && symbols_nonempty(&symbols_arg)?
            && sequence(ctx, &symbols_arg)?
                .first()
                .is_some_and(|s| is_matrix(ctx, s));
        if !symbols_matrix {
            let m = ctx.host.matrix(&system)?;
            let last = m.cols.saturating_sub(1);
            pair = Some((split(&m, 0, last), split(&m, last, m.cols).data));
        }
    }
    let Some((am, b_items)) = pair else {
        return Err(value_error("Invalid arguments"));
    };
    let mut symbols: Vec<Value> = if sym_gen {
        let taken = ctx
            .host
            .take_items(&symbols_arg, am.cols)?
            .unwrap_or_default();
        let mut free: Vec<Expr> = vec![];
        for e in am.data.iter().chain(b_items.iter()) {
            free.extend(c.free_symbols(e));
        }
        let given: Vec<Expr> = taken
            .iter()
            .filter_map(|v| match v {
                Value::Expr(e) => Some(e.clone()),
                _ => None,
            })
            .collect();
        if given.iter().any(|s| free.contains(s)) {
            let name = given
                .first()
                .map(bela_core::display::to_str)
                .unwrap_or_default();
            return Err(value_error(&filldedent(&format!(
                "At least one of the symbols provided already appears in the system to be \
                 solved. One way to avoid this is to use Dummy symbols in the generator, e.g. \
                 numbered_symbols('{}', cls=Dummy)",
                name.trim_end_matches(|c: char| c.is_ascii_digit())
            ))));
        }
        if has_duplicates(ctx, &taken)? {
            return Err(value_error(DUPLICATE));
        }
        taken
    } else {
        items(ctx, &symbols_arg)?
    };
    let mut gen_name = None;
    if symbols.is_empty() {
        symbols = (0..am.cols)
            .map(|_| c.dummy(None, &[], None).map(Value::Expr))
            .collect::<std::result::Result<_, _>>()?;
        let mut all = am.data.clone();
        all.extend(b_items.iter().cloned());
        gen_name = Some(tau_name(ctx, &all));
    }
    let syms = symbols
        .iter()
        .map(|s| ctx.sympify_expr(s))
        .collect::<Result<Vec<_>>>()?;
    // `Add(*[elem*sym for elem, sym in zip(row, symbols) if elem], -bi)`.
    let mut eqs = vec![];
    for (i, bi) in (0..am.rows).zip(b_items.iter()) {
        let mut terms = vec![];
        for (j, s) in (0..am.cols).zip(symbols.iter()) {
            let elem = Value::Expr(am.get(i, j).clone());
            if ctx.truthy(&elem)? {
                terms.push(ctx.host.mul(c, &elem, s)?);
            }
        }
        terms.push(Value::Expr(c.neg(bi)?));
        eqs.push(ctx.convert(&ctx.host.add(c, terms)?)?);
    }
    let Some(sol) = ring_solve(ctx, eqs, &syms)? else {
        return Ok(Value::Expr(c.set_singleton(Compound::EmptySet)));
    };
    let mut set = solution_set(ctx, Some(sol))?;
    if let Some(name) = gen_name {
        let free = c.free_symbols(&set);
        let mut k = 0;
        for s in &syms {
            if free.contains(s) {
                let new = c.symbol(&format!("{name}{k}"));
                k += 1;
                set = c.subs(&set, s, &new)?;
            }
        }
    }
    Ok(Value::Expr(set))
}

/// Columns `from..to` of `m`.
fn split(
    m: &bela_core::matrix_data::Matrix,
    from: usize,
    to: usize,
) -> bela_core::matrix_data::Matrix {
    let cols = to - from;
    let mut data = Vec::with_capacity(m.rows * cols);
    for i in 0..m.rows {
        for j in from..to {
            data.push(m.get(i, j).clone());
        }
    }
    bela_core::matrix_data::Matrix {
        rows: m.rows,
        cols,
        data,
    }
}

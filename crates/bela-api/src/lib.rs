//! **Frozen** (2026-11): this by-name dispatch and the `objects_*` Python-
//! runtime emulation are frozen pending migration to the shared native API
//! (`crate::native`; design: `docs/design/shared-native-api.md`). Do not add
//! names, keywords or object protocols here; add operations to the shared
//! operation table instead. Working code stays until its area is migrated.
//!
//! SymPy's top-level functions by name, over the engine's entry points:
//! `call(c, "limit", [e, x, 0], [("dir", "-")])` is SymPy's
//! `limit(e, x, 0, dir="-")`. This is the generic surface of foreign
//! bindings (the C API's `bela_call`); the Python bindings call the entry
//! points directly.
//!
//! Every argument and result is an expression. Python's containers map to
//! `Tuple`s: a list or tuple result is a `Tuple`, a dict is a `Tuple` of
//! `(key, value)` `Tuple`s in SymPy's insertion order, and `None` is
//! `Ok(None)`. Keyword values are expressions too: booleans are `true` and
//! `false` (or the integers 1 and 0), strings are symbols named by the
//! string (`filter=Symbol("Z")`), and numbers are integers.
#[allow(unused_imports)]
use bela_integrals::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub use inference_sat::Models as SatModels;
mod dispatch;
use dispatch::logic::{self, sat as inference_sat};
use dispatch::solvers::ode as inference_ode;
use dispatch::tensor::{arrays, arrays_explicit};
use dispatch::{geometry, matrices, misc, more, sets, solvers};
pub mod objects;
#[cfg(test)]
mod test_support;

use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Node};

pub use crate::kwargs::Kwargs;

/// The names of this module's own dispatch, sorted (see [`names`]).
const NAMES: &[&str] = &["Matrix", "Tuple"];

/// The names [`call`] dispatches, sorted.
pub fn names() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<&'static str> = SUBMODULE_NAMES.concat();
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// The name lists of this module and its submodules.
const SUBMODULE_NAMES: &[&[&str]] = &[
    NAMES,
    arrays::NAMES,
    arrays_explicit::NAMES,
    geometry::NAMES,
    inference_ode::NAMES,
    logic::NAMES,
    matrices::NAMES,
    misc::NAMES,
    sets::NAMES,
    solvers::NAMES,
];

fn arity(name: &str, args: &[Expr], min: usize, max: usize) -> Result<()> {
    if args.len() < min || args.len() > max {
        return Err(Error::Type(format!(
            "{name}() takes from {min} to {max} positional arguments but {} were given",
            args.len()
        )));
    }
    Ok(())
}

/// A `Tuple`'s items, or the expression alone.
fn items(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => a.to_vec(),
        _ => vec![e.clone()],
    }
}

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// SymPy's `name(*args, **kwargs)` (see the module documentation for the
/// argument and result conventions).
pub fn call(
    c: &Context,
    name: &str,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Result<Option<Expr>> {
    let mut kw = Kwargs::new(name, kwargs);
    let r = dispatch(c, name, args, &mut kw)?;
    kw.finish()?;
    Ok(r)
}

fn dispatch(c: &Context, name: &str, args: &[Expr], kw: &mut Kwargs<'_>) -> Result<Option<Expr>> {
    if let Some(r) = geometry::dispatch(c, name, args, kw)? {
        return Ok(r);
    }
    if let Some(e) = arrays_explicit::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(e) = arrays::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(e) = inference_ode::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(e) = more::dispatch(c, name, args)? {
        return Ok(Some(e));
    }
    if let Some(e) = logic::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(e) = sets::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(e) = matrices::dispatch(c, name, args, kw)? {
        return Ok(Some(e));
    }
    if let Some(r) = solvers::dispatch(c, name, args, kw)? {
        return Ok(r);
    }
    if let Some(r) = misc::dispatch(c, name, args, kw)? {
        return Ok(r);
    }
    let e = match name {
        // `Tuple(*args)`: also how a C caller builds a list argument.
        "Tuple" => {
            let _ = kw.opt_bool("sympify")?;
            c.tuple(args)?
        }
        _ => return Err(Error::Unsupported(format!("no function {name}"))),
    };
    Ok(Some(e))
}

/// An `Integer`'s machine value.
fn integer_value(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootContext {
    /// `integrate(f, *limits)` with SymPy's defaults (`Integral(f,
    /// *limits).doit(deep=False)`). Each limit is a symbol or a `Tuple`
    /// `(x,)` or `(x, a, b)`; without limits `f` must have one free
    /// symbol.
    fn integrate(&self, f: &Expr, limits: &[Expr]) -> Result<Expr>;
    /// `summation(f, *limits)`: `Sum(f, *limits).doit(deep=False)`, the
    /// limits `(i, a, b)` `Tuple`s.
    fn summation(&self, f: &Expr, limits: &[Expr]) -> Result<Expr>;
}

impl RootContext for crate::Context {
    fn integrate(&self, f: &Expr, limits: &[Expr]) -> Result<Expr> {
        bela_integrals::integrate(self, f, limits)
    }
    fn summation(&self, f: &Expr, limits: &[Expr]) -> Result<Expr> {
        let e =
            self.limits_new_evaluate(Compound::Sum, f, &self.api_limits(f, limits)?, 1, true)?;
        if !matches!(e.node(), Node::Compound(Compound::Sum, _)) {
            return Ok(e);
        }
        self.limits_doit(&e, false)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    /// A Python dict as a `Tuple` of `(key, value)` pairs.
    fn pairs_tuple(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr>;
}

impl RootContextInternal for crate::Context {
    fn pairs_tuple(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        let items = pairs
            .into_iter()
            .map(|(k, v)| self.tuple(&[k, v]))
            .collect::<Result<Vec<_>>>()?;
        self.tuple(&items)
    }
}

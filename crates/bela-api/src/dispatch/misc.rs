//! By-name `Order` and `separatevars`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::{Kwargs, arity, items};

/// The names of this module, sorted.
pub(crate) const NAMES: &[&str] = &[
    "O",
    "Order",
    "separatevars",
];

fn truthy(e: &Expr) -> bool {
    !(e.is_zero() || matches!(e.node(), Node::Special(Special::False)))
}

/// A positional flag, else the keyword's.
fn flag(args: &[Expr], i: usize, kw: &mut Kwargs<'_>, name: &str, default: bool) -> Result<bool> {
    match args.get(i) {
        Some(v) => Ok(truthy(v)),
        None => kw.bool(name, default),
    }
}

/// A positional argument, else the keyword's.
fn opt_arg(args: &[Expr], i: usize, kw: &mut Kwargs<'_>, name: &str) -> Option<Expr> {
    args.get(i).cloned().or_else(|| kw.opt_expr(name))
}

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Option<Expr>>> {
    let n_args = |lo: usize, hi: usize| arity(name, args, lo, hi);
    Ok(Some(Some(match name {
        "Order" | "O" => {
            n_args(1, usize::MAX)?;
            // SymPy's `Order.__new__` takes and ignores other keywords
            // (`point=`).
            let _ = kw.opt_expr("point");
            if args.len() == 1 {
                c.order(&args[0], None)?
            } else {
                let vp = args[1..]
                    .iter()
                    .map(|v| match v.node() {
                        Node::Compound(Compound::Tuple, a) if a.len() == 2 => {
                            (a[0].clone(), a[1].clone())
                        }
                        _ => (v.clone(), c.zero()),
                    })
                    .collect::<Vec<_>>();
                c.order(&args[0], Some(&vp))?
            }
        }
        "separatevars" => {
            n_args(1, 4)?;
            let symbols = opt_arg(args, 1, kw, "symbols");
            let dict = flag(args, 2, kw, "dict", false)?;
            let force = flag(args, 3, kw, "force", false)?;
            if dict || symbols.is_some_and(|s| !items(&s).is_empty()) {
                return Err(Error::Unsupported(
                    "separatevars with symbols or dict=True in the C API".into(),
                ));
            }
            c.separatevars(&args[0], force)?
        }
        _ => return Ok(None),
    })))
}

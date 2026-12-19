//! Core state and conversion: `sympify` (`sympy.core.sympify`) and
//! `clear_cache` (`sympy.core.cache`).
//!
//! `sympify` of a SymPy-syntax string is the engine's parser, shared by
//! both adapters (the C API's `bela_sympify` and Python's `sympify`,
//! `S(...)`). Every other object, and a string the native parser does not
//! build, is the host's conversion ([`Host::sympify_with`]): SymPy's
//! Python semantics in the Python adapter, the native rule in C.

use bela_core::{Compound, Node, Special};
use bela_parsing::sympy as parser;

use crate::bind::Args;
use crate::context::{Ctx, SympifyOptions};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static SYMPIFY: Op = Op::function(
    "sympify",
    "sympy.core.sympify.sympify",
    &[
        pos("a", Ty::Any),
        opt("locals", Ty::Any, Lit::None),
        opt("convert_xor", Ty::Truthy, Lit::Bool(true)),
        opt("strict", Ty::Truthy, Lit::Bool(false)),
        opt("rational", Ty::Truthy, Lit::Bool(false)),
        opt("evaluate", Ty::Any, Lit::None),
    ],
    Ty::Any,
    sympify,
)
.identity_on_basic();

pub static CLEAR_CACHE: Op = Op::function(
    "clear_cache",
    "sympy.core.cache.clear_cache",
    &[],
    Ty::Any,
    clear_cache,
);

/// `sympify(a, locals=None, convert_xor=True, strict=False,
/// rational=False, evaluate=None)`.
fn sympify(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    if matches!(v, Value::Expr(_)) || crate::object::instance::basic(&v).is_some() {
        return Ok(v);
    }
    // The options are read (by truth) before the conversion, in order.
    let opts = SympifyOptions {
        locals: a.value(1),
        convert_xor: a.truthy(ctx, 2)?,
        strict: a.truthy(ctx, 3)?,
        rational: a.truthy(ctx, 4)?,
        evaluate: match a.value(5) {
            Value::None => None,
            e => Some(ctx.truthy(&e)?),
        },
    };
    if !opts.strict
        && let Some(text) = ctx.host.sympify_text(&v)
        && let Some(e) = parse_standard(ctx, &text, &opts)
    {
        return Ok(e);
    }
    ctx.host.sympify_with(ctx.core, &v, &opts)
}

/// `parse_expr` of the standard case (no local names, `convert_xor`, not
/// `rational`, evaluating) by the engine's parser, which builds what
/// SymPy's tokenizer and `eval` build. None when the input needs the host
/// (or fails: the host raises SymPy's own error), or the result is a
/// Python tuple or bool in SymPy.
fn parse_standard(ctx: &Ctx<'_>, text: &str, opts: &SympifyOptions) -> Option<Value> {
    let evaluate = opts
        .evaluate
        .unwrap_or_else(bela_core::parameters::evaluate);
    if !opts.locals.is_none() || opts.rational || !opts.convert_xor || !evaluate {
        return None;
    }
    let r = parser::parse_expr(ctx.core, text);
    // An error an evaluation deferred (`Mod(x, 0)`) is the host's to raise.
    if bela_core::take_deferred_error().is_some() {
        return None;
    }
    match r {
        Ok(e)
            if matches!(
                e.node(),
                Node::Compound(Compound::Tuple, _) | Node::Special(Special::True | Special::False)
            ) =>
        {
            None
        }
        Ok(e) => Some(Value::Expr(e)),
        Err(_) => None,
    }
}

/// `clear_cache()`: the engine's memos, then the host's own caches.
fn clear_cache(ctx: &Ctx<'_>, _a: &Args) -> Result<Value> {
    bela_core::clear_memos();
    crate::object::memo::clear_registered();
    ctx.host.clear_cache()?;
    Ok(Value::None)
}

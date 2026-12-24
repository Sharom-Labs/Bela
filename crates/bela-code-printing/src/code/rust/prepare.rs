//! What `rust_code` does to the expression before printing it:
//! `_rewrite_known_functions` (functions the printer can't print
//! rewritten to ones it can) and `function_overrides` (`floor` and
//! `ceiling` replaced by `float_floor` and `float_ceiling`, which are not
//! integers, as Rust's `f64::floor` returns a float).

use std::sync::LazyLock;

use super::super::base::{func_name, rewriteable_function};
use super::super::{CodePrinter, R, resolve};
use crate::assume::{Fact, ask};
use crate::expr::{Context, Expr, Func, Node};
use crate::function::{FunctionDef, FunctionHead};
use crate::rewrite::Target;

/// `float_floor` (`ceiling: false`) and `float_ceiling`: `floor` and
/// `ceiling`, but not integers.
struct FloatRound {
    ceiling: bool,
}

impl FloatRound {
    fn func(&self) -> Func {
        if self.ceiling {
            Func::Ceiling
        } else {
            Func::Floor
        }
    }
}

impl FunctionDef for FloatRound {
    fn is_native(&self) -> bool {
        true
    }

    /// The rounding function's `eval`, with the class's own result kept.
    fn eval(&self, ctx: &Context, args: &[Expr]) -> Option<Expr> {
        let f = self.func();
        let r = ctx.func(f, args).ok()?;
        if matches!(r.node(), Node::Func(g, a) if *g == f && a[..] == args[..]) {
            return None;
        }
        replace_rounds(ctx, &r).ok()
    }

    /// `RoundFunction`'s and the class's facts; `_eval_is_integer` is
    /// False.
    fn fact(&self, args: &[Expr], fact: Fact) -> Option<bool> {
        let x = args.first()?;
        match fact {
            Fact::Integer => Some(false),
            Fact::Finite | Fact::Real => ask(x, fact),
            Fact::Negative | Fact::Nonnegative if !self.ceiling => ask(x, fact),
            Fact::Positive | Fact::Nonpositive if self.ceiling => ask(x, fact),
            _ => None,
        }
    }
}

fn head(name: &str, ceiling: bool) -> FunctionHead {
    FunctionHead::new(name, Some(&[1]), &[], Box::new(FloatRound { ceiling }))
        .expect("consistent assumptions")
}

static FLOAT_FLOOR: LazyLock<FunctionHead> = LazyLock::new(|| head("float_floor", false));
static FLOAT_CEILING: LazyLock<FunctionHead> = LazyLock::new(|| head("float_ceiling", true));

/// The head of `float_floor` or `float_ceiling`, by name.
pub fn float_head(name: &str) -> Option<&'static FunctionHead> {
    match name {
        "float_floor" => Some(&FLOAT_FLOOR),
        "float_ceiling" => Some(&FLOAT_CEILING),
        _ => None,
    }
}

/// `expr.replace(floor, float_floor).replace(ceiling, float_ceiling)`.
fn replace_rounds(c: &Context, e: &Expr) -> crate::Result<Expr> {
    if e.args().is_empty() {
        return Ok(e.clone());
    }
    let args: Vec<Expr> = e
        .args()
        .iter()
        .map(|a| crate::recursion::light(|| replace_rounds(c, a))?)
        .collect::<crate::Result<_>>()?;
    match e.node() {
        Node::Func(Func::Floor, _) => c.apply(&FLOAT_FLOOR, &args),
        Node::Func(Func::Ceiling, _) => c.apply(&FLOAT_CEILING, &args),
        _ if args[..] == e.args()[..] => Ok(e.clone()),
        node => c.rebuild(node, args),
    }
}

/// `_can_print(name)`: a known function, an overridden one, or one with
/// a method.
fn can_print(p: &CodePrinter, name: &str) -> bool {
    p.s.known(name).is_some()
        || super::OVERRIDDEN.contains(&name)
        || resolve(p.class, name).is_some()
}

/// `_collect_functions(expr)`, in the order met.
fn collect_functions(e: &Expr, out: &mut Vec<String>) -> crate::Result<()> {
    if !crate::build::logic::is_expr(e) {
        return Ok(());
    }
    if matches!(e.node(), Node::Func(..) | Node::Apply(..)) {
        let name = func_name(e);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    for a in e.args() {
        crate::recursion::light(|| collect_functions(a, out))??;
    }
    Ok(())
}

/// `printer._rewrite_known_functions(expr)`.
pub fn rewrite_known_functions(p: &CodePrinter, e: &Expr) -> R<Expr> {
    if !crate::build::logic::is_expr(e) {
        return Ok(e.clone());
    }
    let mut names = Vec::new();
    collect_functions(e, &mut names)?;
    let c = e.context();
    let mut e = e.clone();
    for name in names {
        if let Some((target, required)) = rewriteable_function(&name)
            && can_print(p, target)
            && required.iter().all(|f| can_print(p, f))
            && let Some(t) = Target::from_name(target)
        {
            e = c.rewrite(&e, t)?;
        }
    }
    Ok(e)
}

/// What `rust_code` prints for `expr`: its known functions rewritten,
/// and the function overrides applied to an `Expr`.
pub fn prepare(p: &CodePrinter, e: &Expr) -> R<Expr> {
    let e = rewrite_known_functions(p, e)?;
    if !crate::build::logic::is_expr(&e) {
        return Ok(e);
    }
    Ok(replace_rounds(&e.context(), &e)?)
}

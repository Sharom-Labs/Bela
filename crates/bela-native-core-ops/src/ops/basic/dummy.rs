//! `Basic.dummy_eq`: equality up to the renaming of bound symbols (and of
//! the one `Dummy` of the receiver to `symbol`).

use bela_core::{Expr, Node};

use super::SELF;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static DUMMY_EQ: Op = Op::method(
    "Basic.dummy_eq",
    "sympy.core.basic.Basic.dummy_eq",
    "Basic",
    &[
        SELF,
        pos("other", Ty::Basic),
        opt("symbol", Ty::Any, Lit::None),
    ],
    Ty::Truthy,
    dummy_eq,
);

/// `e.as_dummy()`: a symbol's `Dummy` of the same name (keeping only its
/// noncommutativity), else the bound symbols renamed canonically.
fn as_dummy(ctx: &Ctx<'_>, e: &Expr) -> Result<Expr> {
    let c = ctx.core;
    if let Node::Symbol(sym) = e.node() {
        use bela_core::assume::{Fact, ask};
        let given: &[_] = if ask(e, Fact::Commutative) == Some(false) {
            &[(Fact::Commutative, false)]
        } else {
            &[]
        };
        return Ok(c.dummy(Some(sym.name()), given, None)?);
    }
    Ok(c.basic_as_dummy(e)?)
}

fn is_dummy(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.dummy_index().is_some())
}

/// `self.dummy_eq(other, symbol=None)`.
fn dummy_eq(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    let s = as_dummy(ctx, &a.basic(ctx, 0)?)?;
    // `_sympify(other)`: SymPy's strict conversion (a set is a `FiniteSet`).
    let other = match a.value(1) {
        v @ (Value::Expr(_) | Value::Int(_)) => ctx.basic(&v)?,
        v => {
            let opts = crate::context::SympifyOptions {
                strict: true,
                ..Default::default()
            };
            ctx.basic(&ctx.host.sympify_with(ctx.core, &v, &opts)?)?
        }
    };
    let o = as_dummy(ctx, &other)?;
    let eq = |x: &Expr, y: &Expr| {
        ctx.host
            .eq(&Value::Expr(x.clone()), &Value::Expr(y.clone()))
    };
    let mut dummies: Vec<Expr> = c.free_symbols(&s).into_iter().filter(is_dummy).collect();
    if dummies.len() != 1 {
        return Ok(Value::Bool(eq(&s, &o)?));
    }
    let dummy = dummies.pop().expect("one dummy");
    let symbol = match a.value(2) {
        Value::None => {
            let mut symbols: Vec<Expr> = c.free_symbols(&o).into_iter().collect();
            if symbols.len() != 1 {
                return Ok(Value::Bool(eq(&s, &o)?));
            }
            symbols.pop().expect("one symbol")
        }
        v => ctx.basic(&v)?,
    };
    // `tmp = dummy.__class__()`.
    let tmp = c.dummy(None, &[], None)?;
    let replace = |e: &Expr, old: Expr| -> Result<Expr> {
        let mut map = bela_core::hash::ExprMap::default();
        map.insert(old, tmp.clone());
        Ok(bela_core::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0))
    };
    let l = replace(&s, dummy)?;
    let r = replace(&o, symbol)?;
    Ok(Value::Bool(eq(&l, &r)?))
}

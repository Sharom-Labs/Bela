//! `conjuncts`/`disjuncts` (`And.make_args`/`Or.make_args`: frozensets)
//! and the propositional knowledge base `PropKB`'s `tell`, `ask` and
//! `retract`.
//!
//! A `PropKB` keeps its clauses in a Python `set` attribute, `clauses_`,
//! which callers read (and SymPy's `KB.clauses` sorts). The class stays a
//! host class; its methods are table operations that read and update that
//! attribute through the host (`clauses_.add`, `clauses_.discard`), so
//! the set is the one SymPy's methods would have built, in the same order.
//! A host without objects (C) passes the clause set itself as the
//! receiver: `ask` reads it, and `tell`/`retract` return the updated set
//! (C's values are immutable, as for the in-place matrix methods).
#[allow(unused_imports)]
use bela_logic::prelude::*;

use bela_core::{Compound, Error, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `cls.make_args(v)` for `cls` `And` (`kind`) or `Or`: an instance's
/// `_argset`, else `frozenset([sympify(v)])` (a string is sympified, not
/// split; `sympify` keeps `None` and containers, and a container is
/// unhashable).
pub fn make_args(ctx: &Ctx<'_>, v: &Value, kind: Compound) -> Result<Vec<Value>> {
    if let Value::Expr(e) = v
        && matches!(e.node(), Node::Compound(k, _) if *k == kind)
    {
        return Ok(ctx
            .core
            .boolean_argset(e)
            .into_iter()
            .map(Value::Expr)
            .collect());
    }
    let v = ctx.sympify(v)?;
    if let Value::List(_) | Value::Dict(_) | Value::Set(_) = v {
        let t = v.builtin_type_name().unwrap_or("object");
        let plain = format!("unhashable type: '{t}'");
        let message = if ctx.host.cpython_minor() >= 14 {
            format!("cannot use '{t}' as a set element ({plain})")
        } else {
            plain
        };
        return Err(NativeError::Core(Error::Type(message)));
    }
    Ok(vec![v])
}

pub static CONJUNCTS: Op = Op::function(
    "conjuncts",
    "sympy.logic.boolalg.conjuncts",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        Ok(Value::FrozenSet(make_args(
            ctx,
            &a.value(0),
            Compound::And,
        )?))
    },
)
.fast(crate::op::Fast::MakeArgs(true));

pub static DISJUNCTS: Op = Op::function(
    "disjuncts",
    "sympy.logic.boolalg.disjuncts",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| Ok(Value::FrozenSet(make_args(ctx, &a.value(0), Compound::Or)?)),
)
.fast(crate::op::Fast::MakeArgs(false));

/// `conjuncts(to_cnf(sentence))`.
fn clauses_of(ctx: &Ctx<'_>, sentence: &Value) -> Result<Vec<Value>> {
    let cnf = super::logic::to_cnf_value(ctx, sentence)?;
    make_args(ctx, &cnf, Compound::And)
}

/// Set membership of two clauses (expressions, or `None`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Expr(x), Value::Expr(y)) => x == y,
        (Value::None, Value::None) => true,
        _ => false,
    }
}

/// `PropKB.tell` (`add`) or `retract` (`discard`).
fn update(ctx: &Ctx<'_>, kb: &Value, sentence: &Value, add: bool) -> Result<Value> {
    let clauses = clauses_of(ctx, sentence)?;
    match kb {
        Value::Set(xs) | Value::FrozenSet(xs) => {
            let mut out = xs.clone();
            for c in clauses {
                let at = out.iter().position(|x| same(x, &c));
                match (add, at) {
                    (true, None) => out.push(c),
                    (false, Some(i)) => {
                        out.remove(i);
                    }
                    _ => {}
                }
            }
            Ok(Value::Set(out))
        }
        _ => {
            let set = ctx.host.get_method(kb, "clauses_")?;
            let name = if add { "add" } else { "discard" };
            for c in clauses {
                ctx.host.call_method(&set, name, vec![c], vec![])?;
            }
            Ok(Value::None)
        }
    }
}

pub static PROPKB_TELL: Op = Op::method(
    "PropKB.tell",
    "sympy.logic.inference.PropKB.tell",
    "PropKB",
    &[pos("self", Ty::Any), pos("sentence", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| update(ctx, &a.value(0), &a.value(1), true),
);

pub static PROPKB_RETRACT: Op = Op::method(
    "PropKB.retract",
    "sympy.logic.inference.PropKB.retract",
    "PropKB",
    &[pos("self", Ty::Any), pos("sentence", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| update(ctx, &a.value(0), &a.value(1), false),
);

pub static PROPKB_ASK: Op = Op::method(
    "PropKB.ask",
    "sympy.logic.inference.PropKB.ask",
    "PropKB",
    &[pos("self", Ty::Any), pos("query", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let kb = a.value(0);
        let clauses = match &kb {
            Value::Set(_) | Value::FrozenSet(_) => kb.clone(),
            _ => ctx.host.get_method(&kb, "clauses_")?,
        };
        super::logic_inference::entails(ctx, &a.value(1), &clauses)
    },
);

/// The abstract `KB` methods: `raise NotImplementedError`.
fn not_implemented(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Err(NativeError::Core(Error::NotImplemented(String::new())))
}

pub static KB_TELL: Op = Op::method(
    "KB.tell",
    "sympy.logic.inference.KB.tell",
    "KB",
    &[pos("self", Ty::Any), pos("sentence", Ty::Any)],
    Ty::Any,
    not_implemented,
);

pub static KB_ASK: Op = Op::method(
    "KB.ask",
    "sympy.logic.inference.KB.ask",
    "KB",
    &[pos("self", Ty::Any), pos("query", Ty::Any)],
    Ty::Any,
    not_implemented,
);

pub static KB_RETRACT: Op = Op::method(
    "KB.retract",
    "sympy.logic.inference.KB.retract",
    "KB",
    &[pos("self", Ty::Any), pos("sentence", Ty::Any)],
    Ty::Any,
    not_implemented,
);

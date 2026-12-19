//! `Basic`'s substitution methods: `subs` (SymPy's argument reading and
//! ordering over values, one engine step per pair), `xreplace` (`Basic`'s
//! structural replacement, `Atom`'s `rule.get(self, self)`), and
//! `EvalfMixin.evalf` / `N`.

use bela_core::Error;

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varkw};
use crate::value::Value;

pub mod dummy;
pub mod evalf;
pub mod free;
pub mod query;
pub mod replace;
pub mod rewrite;
pub mod subs;
pub use subs::subs_pairs;

pub use dummy::DUMMY_EQ;
pub use evalf::{EVALF, MINMAX_EVALF, MINMAX_N, N};
pub use free::{
    ADD_AS_COEFF_ADD, CoeffAddDecision, EXPR_AS_COEFF_ADD, HAS_FREE, HAS_XFREE,
    NUMBER_AS_COEFF_ADD, coeff_add_decision, has_free,
};
pub use query::{ATOMS, COUNT, FIND, HAS, MATCH, MATCHES};
pub use replace::{REPLACE, replace};
pub use rewrite::REWRITE;

const SELF: Param = pos("self", Ty::Basic);

pub static SUBS: Op = Op::method(
    "Basic.subs",
    "sympy.core.basic.Basic.subs",
    "Basic",
    &[
        SELF,
        pos("arg1", Ty::Any),
        opt("arg2", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Basic,
    subs::subs,
);

pub static XREPLACE: Op = Op::method(
    "Basic.xreplace",
    "sympy.core.basic.Basic.xreplace",
    "Basic",
    &[SELF, pos("rule", Ty::Any)],
    Ty::Any,
    xreplace,
);

pub static ATOM_XREPLACE: Op = Op::method(
    "Atom.xreplace",
    "sympy.core.basic.Atom.xreplace",
    "Atom",
    &[
        SELF,
        pos("rule", Ty::Any),
        opt("hack2", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    atom_xreplace,
)
.fast(crate::op::Fast::MappingGet);

/// The value `rule` maps the expression `key` to (`rule[key]` for a key
/// equal to it), if any.
fn lookup(ctx: &Ctx<'_>, rule: &[(Value, Value)], key: &bela_core::Expr) -> Option<Value> {
    rule.iter()
        .find(|(k, _)| match k {
            Value::Expr(e) => e == key,
            _ => ctx.convert(k).is_ok_and(|e| e == *key),
        })
        .map(|(_, v)| v.clone())
}

/// `rule[node]` of a rule that is not a mapping: the error Python's
/// subscript raises (`self in rule` held).
fn subscript_error(ctx: &Ctx<'_>, rule: &Value, node: &Value) -> NativeError {
    let t = ctx.host.type_name(rule);
    NativeError::Core(Error::Type(match t.as_str() {
        "list" | "tuple" => format!(
            "{t} indices must be integers or slices, not {}",
            ctx.host.type_name(node)
        ),
        _ => format!("'{t}' object is not subscriptable"),
    }))
}

/// `Basic.xreplace(rule)`: `rule[self]` when `self` is a key (the value as
/// given), else the arguments replaced structurally and the node rebuilt.
fn xreplace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (recv, rule) = (a.value(0), a.value(1));
    let root = ctx.convert(&recv)?;
    let kv = match ctx.items(&rule)? {
        Some(Items::Mapping(kv)) => kv,
        // A rule that is not a mapping: SymPy's `node in rule` holds for
        // an equal item, and `rule[node]` then fails.
        Some(Items::Sequence(xs) | Items::Set(xs)) => {
            let items = xs
                .iter()
                .filter_map(|x| ctx.convert(x).ok())
                .collect::<Vec<_>>();
            let hit = bela_core::traverse::post_order(std::slice::from_ref(&root))
                .into_iter()
                .rev()
                .find(|n| items.contains(n));
            return match hit {
                Some(n) => Err(subscript_error(ctx, &rule, &Value::Expr(n))),
                None => Ok(recv),
            };
        }
        None => {
            return Err(NativeError::Core(Error::Type(format!(
                "argument of type '{}' is not iterable",
                ctx.host.type_name(&rule)
            ))));
        }
    };
    if let Some(v) = lookup(ctx, &kv, &root) {
        return Ok(v);
    }
    if kv.is_empty() {
        return Ok(recv);
    }
    let mut map = bela_core::hash::ExprMap::default();
    for (k, v) in &kv {
        if let Ok(k) = ctx.convert(k) {
            map.insert(k, ctx.basic(v)?);
        }
    }
    let out =
        ctx.detached(|| bela_core::subs::xreplace_user(std::slice::from_ref(&root), &map))?;
    let r = out.into_iter().next().expect("one root");
    // Unchanged is the same node, not an equal one (a `Subs` with renamed
    // variables is equal to the receiver, and SymPy returns it).
    Ok(if r.id() == root.id() {
        recv
    } else {
        Value::Expr(r)
    })
}

/// `Atom.xreplace(rule, hack2=False)`: `rule.get(self, self)`.
fn atom_xreplace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (recv, rule) = (a.value(0), a.value(1));
    if let Some(hit) = ctx.host.mapping_get(&rule, &recv)? {
        return Ok(hit.unwrap_or(recv));
    }
    match ctx.items(&rule)? {
        Some(Items::Mapping(kv)) => {
            let key = ctx.convert(&recv)?;
            Ok(lookup(ctx, &kv, &key).unwrap_or(recv))
        }
        _ => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'get'",
            ctx.host.type_name(&rule)
        )))),
    }
}

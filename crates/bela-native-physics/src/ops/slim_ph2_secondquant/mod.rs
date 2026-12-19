//! Secondquant constructor and property policy over immutable engine nodes.
use crate::object::{attr, iter};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr, Node, Number};
use bela_physics::{
    prelude::*,
    secondquant::{self as sq, SqClass},
};

pub(super) fn exprs(c: &Ctx<'_>, seq: &Value) -> Result<Vec<Expr>> {
    let cursor = iter::of(c, seq)?;
    let mut result = Vec::new();
    loop {
        let value = match &cursor {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(value) = value else {
            return Ok(result);
        };
        result.push(c.sympify_expr(&value)?);
    }
}
fn is_none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn kind(c: &Ctx<'_>, class: &Value) -> Result<SqClass> {
    let name = c.string(&attr::get(c, class, "_sq_kind")?, "_sq_kind")?;
    SqClass::from_name(&name).ok_or_else(|| Error::Type(format!("unknown class {name}")).into())
}
pub static NEW: Op = Op::function(
    "_sq_new",
    "sympy_bela._runtime._sq_new",
    &[
        pos("cls", Ty::Any),
        pos("args", Ty::Any),
        opt("fermi_level", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let cls = a.value(0);
        let args = c.host.tuple_items(&a.value(1))?;
        let level = a.value(2);
        let level = if is_none(c, &level) {
            0
        } else {
            c.index(&level, "fermi_level")?
        };
        let k = kind(c, &cls)?;
        let item = |i: usize| {
            args.get(i)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))
        };
        let one = |i: usize| c.sympify_expr(item(i)?);
        let value = match k {
            SqClass::AntiSymmetricTensor => {
                c.core
                    .sq_antisymmetric_tensor(&one(0)?, exprs(c, item(1)?)?, exprs(c, item(2)?)?)
            }
            SqClass::Commutator if (0..2).any(|i| args.get(i).is_some_and(|v| is_none(c, v))) => {
                let first = if is_none(c, item(0)?) {
                    None
                } else {
                    Some(one(0)?)
                };
                if !is_none(c, item(1)?) {
                    one(1)?;
                }
                if let Some(first) = first {
                    c.core.sq_commutator(&first, &c.core.zero())?;
                }
                return Ok(Value::Expr(c.core.zero()));
            }
            SqClass::Commutator | SqClass::PermutationOperator => {
                c.core.sq_new(k, vec![one(0)?, one(1)?])
            }
            k if k.is_fermion_state() => c.core.sq_fermion_state(k, exprs(c, item(0)?)?, level),
            k if k.is_state() => c
                .core
                .tuple(&exprs(c, item(0)?)?)
                .and_then(|t| c.core.sq_new(k, vec![t])),
            _ => c.core.sq_new(k, vec![one(0)?]),
        }?;
        if matches!(value.node(), Node::Compound(head, _) if SqClass::of(*head) == Some(k)) {
            c.host.allocate_expression_class(&cls, &value)
        } else {
            Ok(Value::Expr(value))
        }
    },
)
.borrow_objects();
pub static OP: Op = Op::function(
    "_sq_op",
    "sympy_bela._runtime._sq_op",
    &[pos("op", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let op = a.value(0);
        let e = c.convert(&op)?;
        let name = c.string(&a.value(1), "name")?;
        let missing = || {
            Error::Attribute(format!(
                "'{}' object has no attribute '{name}'",
                c.host.type_name(&op)
            ))
        };
        let state = e.args().first().ok_or_else(missing)?;
        let (restricted, flags) = sq::fermion_properties(&e);
        Ok(match name.as_str() {
            "is_symbolic" => Value::Bool(!matches!(state.as_number(), Some(Number::Integer(_)))),
            "is_restricted" => Value::int(restricted as i64),
            "is_above_fermi" | "is_below_fermi" | "is_only_below_fermi" | "is_only_above_fermi" => {
                let i = [
                    "is_above_fermi",
                    "is_below_fermi",
                    "is_only_below_fermi",
                    "is_only_above_fermi",
                ]
                .iter()
                .position(|n| *n == name)
                .unwrap();
                Value::Bool(flags[i])
            }
            "is_q_creator" => Value::int(sq::is_q_creator(&e).ok_or_else(missing)? as i64),
            "is_q_annihilator" => Value::int(sq::is_q_annihilator(&e).ok_or_else(missing)? as i64),
            "is_only_q_creator" => Value::Bool(sq::is_only_q_creator(&e).ok_or_else(missing)?),
            "is_only_q_annihilator" => {
                Value::Bool(sq::is_only_q_annihilator(&e).ok_or_else(missing)?)
            }
            "_sortkey" => match sq::operator_key(&e) {
                Some(k) => Value::Tuple(vec![
                    Value::int(k.rank as i64),
                    Value::str(&k.label),
                    Value::int(c.host.hash_value(&op)?),
                ]),
                None => Value::None,
            },
            _ => return Err(missing().into()),
        })
    },
)
.borrow_objects();
pub static INDEX: Op = Op::function(
    "_sq_index_key",
    "sympy_bela._runtime._sq_index_key",
    &[pos("index", Ty::Any)],
    Ty::Any,
    |c, a| {
        let index = a.value(0);
        let k = sq::index_key(&c.convert(&index)?);
        Ok(Value::Tuple(vec![
            Value::int(k.rank as i64),
            Value::str(&k.label),
            Value::int(c.host.hash_value(&index)?),
        ]))
    },
)
.borrow_objects();
pub static FERMI: Op = Op::function(
    "_sq_fermi_level",
    "sympy_bela._runtime._sq_fermi_level",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::int(sq::fermi_level(kind(c, &a.value(0))?))),
)
.borrow_objects();
crate::register_ops! { NEW, OP, INDEX, FERMI, }

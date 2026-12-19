//! Ordered scalar transformations of Dyadic components.
use super::{dyadic_state, kinematics::item};
use crate::object::{attr, iter, list};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

pub fn map(
    c: &Ctx<'_>,
    this: &Value,
    op: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    let mut out = dyadic_state::make(c, Value::int(0))?;
    let items = list::new(Vec::new());
    let function = if op == "applyfunc" {
        let function = args
            .first()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        if !c.host.is_callable(function) {
            return Err(Error::Type("`f` must be callable.".into()).into());
        }
        Some(function)
    } else {
        None
    };
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor)? {
        let coefficient = item(c, &term, 0)?;
        let value = if op == "applyfunc" {
            c.host
                .call_object(function.expect("validated callable"), vec![coefficient])?
        } else {
            attr::call_kw(c, &coefficient, op, args.to_vec(), kwargs.to_vec())?
        };
        if op == "applyfunc" {
            let left = item(c, &term, 1)?;
            let outer = attr::call(c, &left, "outer", vec![item(c, &term, 2)?])?;
            let product = raw_ops::binary(c, Arith::Mul, &value, &outer)?;
            out = raw_ops::binary(c, Arith::Add, &out, &product)?;
        } else {
            let tuple = Value::Tuple(vec![value, item(c, &term, 1)?, item(c, &term, 2)?]);
            if op == "xreplace" {
                list::append(&items, tuple)?;
            } else {
                let one = Value::Shared(list::new(vec![tuple]).object());
                let dyadic = dyadic_state::make(c, one)?;
                out = raw_ops::binary(c, Arith::Add, &out, &dyadic)?;
            }
        }
    }
    if op == "xreplace" {
        dyadic_state::make(c, Value::Shared(items.object()))
    } else {
        Ok(out)
    }
}
pub fn eval(c: &Ctx<'_>, this: &Value, prec: i64) -> Result<Value> {
    if c.host.len_object(&attr::get(c, this, "args")?)? == 0 {
        return Ok(this.clone());
    }
    let kwargs = vec![("n".into(), Value::int(bela_core::prec_to_dps(prec)))];
    let items = list::new(Vec::new());
    let cursor = iter::of(c, &attr::get(c, this, "args")?)?;
    while let Some(term) = c.host.next_object(&cursor)? {
        let coefficient = item(c, &term, 0)?;
        let value = attr::call_kw(c, &coefficient, "evalf", vec![], kwargs.clone())?;
        list::append(
            &items,
            Value::Tuple(vec![value, item(c, &term, 1)?, item(c, &term, 2)?]),
        )?;
    }
    dyadic_state::make(c, Value::Shared(items.object()))
}

pub static APPLY: Op = Op::method(
    "PhysicsDyadic.applyfunc",
    "sympy.physics.vector.dyadic.Dyadic.applyfunc",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "applyfunc", &[a.value(1)], &[]),
)
.source_frame();
pub static DOIT: Op = Op::method(
    "PhysicsDyadic.doit",
    "sympy.physics.vector.dyadic.Dyadic.doit",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    |c, a| map(c, &a.value(0), "doit", &[], &a.varkw),
)
.source_frame();
pub static SIMPLIFY: Op = Op::method(
    "PhysicsDyadic.simplify",
    "sympy.physics.vector.dyadic.Dyadic.simplify",
    "PhysicsDyadic",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "simplify", &[], &[]),
)
.source_frame();
pub static SUBS: Op = Op::method(
    "PhysicsDyadic.subs",
    "sympy.physics.vector.dyadic.Dyadic.subs",
    "PhysicsDyadic",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| map(c, &a.value(0), "subs", &a.varargs, &a.varkw),
)
.source_frame();
pub static XREPLACE: Op = Op::method(
    "PhysicsDyadic.xreplace",
    "sympy.physics.vector.dyadic.Dyadic.xreplace",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("rule", Ty::Any)],
    Ty::Any,
    |c, a| map(c, &a.value(0), "xreplace", &[a.value(1)], &[]),
)
.source_frame();
pub static EVAL: Op = Op::method(
    "PhysicsDyadic._eval_evalf",
    "sympy.physics.vector.dyadic.Dyadic._eval_evalf",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    |c, a| eval(c, &a.value(0), a.int(c, 1)?),
)
.source_frame();
crate::register_ops! { APPLY, DOIT, SIMPLIFY, SUBS, XREPLACE, EVAL, }

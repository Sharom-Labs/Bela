//! Control argument helpers and transfer-function method transport. All
//! mathematics delegates to the existing engine; callbacks use object slots.
use super::slim_ph1_protocol::*;
use crate::object::{attr, base};
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_physics::control::Properness;
#[allow(unused_imports)]
use bela_physics::prelude::*;
pub static FLATTEN: Op = Op::function(
    "_slim_ph1_control_flatten",
    "sympy_bela._runtime._slim_ph1_control_flatten",
    &[pos("args", Ty::Any), pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        let mut out = vec![];
        let it = c.host.iterator(&a.value(0))?;
        while let Some(v) = c.host.next_object(&it)? {
            if c.host.instance_of(&v, &a.value(1))? {
                out.extend(list(c, &attr::get(c, &v, "args")?)?);
            } else {
                out.push(v);
            }
        }
        Ok(Value::Tuple(out))
    },
)
.borrow_objects();
pub static COMPATIBLE: Op = Op::function(
    "_slim_ph1_control_mat_compatible",
    "sympy_bela._runtime._slim_ph1_control_mat_compatible",
    &[pos("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let values = list(c, &a.value(0))?;
        for pair in values.windows(2) {
            let left = control_field(c, &pair[0], "num_outputs")?;
            let right = control_field(c, &pair[1], "num_inputs")?;
            if c.truthy(&c.host.rich_compare("!=", &left, &right)?)? {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(true))
    },
)
.borrow_objects();
pub static TF_METHOD: Op = Op::function(
    "_slim_ph1_control_tf_method",
    "sympy_bela._runtime._slim_ph1_control_tf_method",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("args", Ty::Any),
        pos("kwargs", Ty::Any),
    ],
    Ty::Any,
    tf_method,
)
.borrow_objects();
pub static ROOTS: Op = Op::function(
    "_slim_ph1_control_roots",
    "sympy_bela._runtime._slim_ph1_control_roots",
    &[pos("poly", Ty::Any), pos("var", Ty::Any)],
    Ty::Any,
    roots,
)
.borrow_objects();
crate::register_ops! {FLATTEN,COMPATIBLE,TF_METHOD,ROOTS}
fn tf_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = text(c, &a.value(1))?;
    let args = list(c, &a.value(2))?;
    let tf = c.convert(&a.value(0))?;
    let at = |i: usize| -> Result<&Value> {
        args.get(i)
            .ok_or_else(|| Error::Index("tuple index out of range".into()).into())
    };
    let proper = match name.as_str() {
        "is_proper" => Some(Properness::Proper),
        "is_strictly_proper" => Some(Properness::StrictlyProper),
        "is_biproper" => Some(Properness::Biproper),
        _ => None,
    };
    if let Some(kind) = proper {
        let value = c.core.control_tf_properness(&tf, kind)?;
        return Ok(if kind == Properness::Biproper {
            Value::Bool(value)
        } else {
            Value::Expr(c.core.boolean(value))
        });
    }
    let result = match name.as_str() {
        "neg" => c.core.control_tf_neg(&tf)?,
        "pow" => c.core.control_tf_pow(&tf, &expr(c, at(0)?)?)?,
        "simplify" => c.core.control_tf_cancel(&tf)?,
        "evalf" => {
            let n = c.host.index_integer(at(0)?)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
            match c.core.control_tf_evalf(&tf, n)? {
                Some(e) => e,
                None => return strict(c, &Value::None),
            }
        }
        _ => {
            return Err(Error::NotImplemented(format!(
                "TransferFunction.{name} is not ported yet"
            ))
            .into());
        }
    };
    flag(c, "TransferFunction", false)?;
    Ok(Value::Expr(result))
}
fn roots(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let poly = a.value(0);
    let var = a.value(1);
    let roots = base::call_global(
        c,
        "sympy",
        "roots",
        vec![poly.clone(), var.clone()],
        vec![("multiple".into(), Value::Bool(true))],
        |c, v| table(c, "roots", v, vec![("multiple".into(), Value::Bool(true))]),
    )?;
    let degree = base::call_global(c, "sympy", "degree", vec![poly.clone()], vec![], |c, v| {
        table(c, "degree", v, vec![])
    })?;
    let n = c.host.sequence_len(&roots)?;
    if c.host.eq(&Value::int_u64(n as u64), &degree)? {
        return Ok(roots);
    }
    let range = base::call_global(c, "builtins", "range", vec![degree], vec![], |c, v| {
        let n =
            c.host.index_integer(&v[0])?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
        Ok(Value::List((0..n).map(Value::int).collect()))
    })?;
    let mut out = vec![];
    let it = c.host.iterator(&range)?;
    while let Some(k) = c.host.next_object(&it)? {
        out.push(base::call_global(
            c,
            "sympy",
            "rootof",
            vec![poly.clone(), var.clone(), k],
            vec![],
            |c, v| table(c, "rootof", v, vec![]),
        )?);
    }
    Ok(Value::List(out))
}

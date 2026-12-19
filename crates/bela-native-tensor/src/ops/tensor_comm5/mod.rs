//! Commutation-field shapes over tensor heads and canonicalization metadata.
use crate::op::pos;
use crate::{Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_tensor::tens as tn;
use bela_tensor::tens::manager;
fn basic(c: &Ctx<'_>, v: &Value) -> Result<Option<bela_core::Expr>> {
    Ok(match v {
        Value::Expr(e) => Some(e.clone()),
        _ => c.host.basic_expr(v)?,
    })
}
fn comm(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    if let Some(e) = basic(c, v)?
        && tn::is_head(&e)
    {
        return Ok(tn::head_comm(&e));
    }
    let value = c.host.get_attr(v, "comm")?;
    Ok(c.index(&value, "comm")? as usize)
}
fn symmetry(c: &Ctx<'_>, v: &Value) -> Result<(Value, Value)> {
    if let Some(e) = basic(c, v)?
        && tn::is_head(&e)
    {
        let s = tn::head_symmetry(&e);
        return Ok((
            Value::Expr(s.args()[0].clone()),
            Value::Expr(s.args()[1].clone()),
        ));
    }
    let s = c.host.get_attr(v, "symmetry")?;
    Ok((
        c.host.get_attr(&s, "base")?,
        c.host.get_attr(&s, "generators")?,
    ))
}
pub static COMMUTES: Op = Op::method(
    "TensorHead.commutes_with",
    "sympy.tensor.tensor.TensorHead.commutes_with",
    "TensorHead",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        let (i, j) = (comm(c, &a.value(0))?, comm(c, &a.value(1))?);
        Ok(manager::get_comm(i, j)
            .map(Value::int)
            .unwrap_or(Value::None))
    },
);
pub static COMPONENTS: Op = Op::function(
    "components_canon_args",
    "sympy.tensor.tensor.components_canon_args",
    &[pos("components", Ty::Any)],
    Ty::Any,
    |c, a| {
        let items = crate::context::readers::list(c, &a.value(0))?;
        let mut groups: Vec<(Value, i64)> = vec![];
        let mut previous = Value::None;
        for item in items {
            let same = match (&item, &previous) {
                (Value::Expr(a), Value::Expr(b)) if tn::is_head(a) && tn::is_head(b) => a == b,
                _ => c.host.eq(&item, &previous)?,
            };
            if same {
                let last = groups
                    .last_mut()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                last.1 += 1;
            } else {
                previous = item.clone();
                groups.push((item, 1));
            }
        }
        let mut out = vec![];
        for (head, n) in groups {
            let id = comm(c, &head)?;
            let com = if id < 2 {
                Some(id as i64)
            } else {
                manager::get_comm(id, id)
            };
            let (base, gens) = symmetry(c, &head)?;
            out.push(Value::Tuple(vec![
                base,
                gens,
                Value::int(n),
                com.map(Value::int).unwrap_or(Value::None),
            ]));
        }
        Ok(Value::List(out))
    },
);

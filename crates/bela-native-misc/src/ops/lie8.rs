//! Basic roots over live rank arithmetic and retained assignment protocols.
use crate::{Arith, Ctx, NativeError, Op, Result, Ty, Value, op::pos};
use bela_core::Error;
use bela_liealgebras::Series;
use bela_liealgebras::roots::basic_root_by;

pub fn rank(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    crate::object::attr::get(c, receiver, "n")
}

pub fn repeat(c: &Ctx<'_>, count: &Value) -> Result<Value> {
    let Some(count_data) = super::lie7::operand(c, count, "__rmul__")? else {
        return c
            .host
            .binary_object("*", &Value::List(vec![Value::int(0)]), count)?
            .ok_or_else(|| Error::Unsupported("runtime root repetition".into()).into());
    };
    if !matches!(count_data, Value::Int(_) | Value::Bool(_))
        && !c.host.supports_index(&count_data)?
    {
        return Err(Error::Type(format!(
            "can't multiply sequence by non-int of type '{}'",
            c.host.type_name(count)
        ))
        .into());
    }
    let number = match &count_data {
        Value::Int(n) => n.clone(),
        Value::Bool(n) => i64::from(*n).into(),
        _ => c.host.index_integer(&count_data)?,
    };
    let count = number
        .to_i64()
        .ok_or_else(|| {
            Error::Overflow(format!(
                "cannot fit '{}' into an index-sized integer",
                c.host.type_name(count)
            ))
        })?
        .max(0) as usize;
    let mut items = Vec::new();
    items
        .try_reserve_exact(count)
        .map_err(|_| NativeError::Memory)?;
    items.resize(count, Value::int(0));
    Ok(Value::List(items))
}

pub fn basic(c: &Ctx<'_>, receiver: &Value, i: &Value, j: &Value, series: Series) -> Result<Value> {
    basic_root_by(
        series,
        || {
            let count = if series == Series::E {
                Value::int(8)
            } else {
                let n = rank(c, receiver)?;
                if series == Series::A {
                    super::lie7::binary(c, Arith::Add, &n, &Value::int(1))?
                } else {
                    n
                }
            };
            repeat(c, &count)
        },
        |root, first, sign| {
            c.host
                .set_item_object(c, root, if first { i } else { j }, Value::int(sign))
        },
    )
}

macro_rules! roots {
    ($($id:ident, $owner:literal, $module:literal, $series:ident;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".basic_root"),
            concat!("sympy.liealgebras.", $module, ".", $owner, ".basic_root"), $owner,
            &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)], Ty::Any,
            |c, a| basic(c, &a.value(0), &a.value(1), &a.value(2), Series::$series)).borrow_objects();
    )*};
}
roots! {
    A_BASIC, "TypeA", "type_a", A;
    B_BASIC, "TypeB", "type_b", B;
    C_BASIC, "TypeC", "type_c", C;
    D_BASIC, "TypeD", "type_d", D;
    E_BASIC, "TypeE", "type_e", E;
    F_BASIC, "TypeF", "type_f", F;
}

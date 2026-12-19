//! Actual child-rank text/list ranges, without checked series snapshots.
use super::{lie7::binary, lie10::child_method};
use crate::{Arith, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;

fn ranked(c: &Ctx<'_>, receiver: &Value, roots: bool) -> Result<Value> {
    let n = child_method(c, receiver, "rank")?;
    let end = binary(c, Arith::Add, &n, &Value::int(1))?;
    let end = c.host.index_integer(&end)?;
    let end = if end.is_negative() {
        1
    } else {
        // Neither the returned list nor the joined text can fit in memory
        // when its positive range is larger than the native address space.
        end.to_i64().ok_or(Error::Memory)?
    };
    if roots {
        Ok(Value::str(
            &(1..end)
                .map(|i| format!("alpha[{i}]"))
                .collect::<Vec<_>>()
                .join(" + "),
        ))
    } else {
        Ok(Value::List(
            (1..end).map(|i| Value::str(&format!("r{i}"))).collect(),
        ))
    }
}
macro_rules! methods {
    ($($id:ident, $owner:literal, $module:literal, $method:literal, $roots:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner,".",$method),
            concat!("sympy.liealgebras.",$module,".",$owner,".",$method),$owner,
            &[pos("self",Ty::Any)],Ty::Any, |c,a| ranked(c,&a.value(0),$roots)).borrow_objects();
    )*};
}
methods! {
    ROOT_SPACE, "RootSystem", "root_system", "root_space", true;
    GENERATORS, "WeylGroup", "weyl_group", "generators", false;
}

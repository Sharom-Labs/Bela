//! Live child-state forwarding and the iterable/equality Weyl reducer.
use crate::{Ctx, Op, Result, Ty, Value, op::pos};

pub fn child_method(c: &Ctx<'_>, receiver: &Value, method: &str) -> Result<Value> {
    crate::method_dispatch::child(c, receiver, "cartan_type", method, vec![])
}
macro_rules! forwards {
    ($($id:ident, $method:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!("RootSystem.", $method),
            concat!("sympy.liealgebras.root_system.RootSystem.", $method), "RootSystem",
            &[pos("self", Ty::Any)], Ty::Any,
            |c,a| child_method(c, &a.value(0), $method)).borrow_objects();
    )*};
}
forwards! { CARTAN_MATRIX, "cartan_matrix"; DYNKIN_DIAGRAM, "dynkin_diagram"; }

pub fn delete_doubles(c: &Ctx<'_>, reflections: &Value) -> Result<Value> {
    let copy = c.host.list_value(reflections)?;
    let iterator = c.host.iterator(&copy)?;
    let mut items = Vec::new();
    while let Some(item) = c.host.next_object(&iterator)? {
        items.push(item);
    }
    // The native vector now owns the shallow list. Do not keep a second list
    // alive across equality calls: removed elements must finalize on schedule.
    drop(iterator);
    drop(copy);
    let result =
        bela_liealgebras::weyl_matrix::delete_doubles_owned(items, |left, right| {
            match c.host.runtime_equal(left, right)? {
                Some(result) => c.host.truthy(&result),
                None => c.host.eq(left, right),
            }
        })?;
    Ok(Value::List(result))
}
pub static DELETE_DOUBLES: Op = Op::method(
    "WeylGroup.delete_doubles",
    "sympy.liealgebras.weyl_group.WeylGroup.delete_doubles",
    "WeylGroup",
    &[pos("self", Ty::Any), pos("reflections", Ty::Any)],
    Ty::Any,
    |c, a| delete_doubles(c, &a.value(1)),
)
.borrow_objects();

//! Root methods built from retained dispatch and callback-aware row protocols.
use crate::{Ctx, Op, Result, Ty, Value, method_dispatch as methods, op::pos};
use bela_core::Error;
fn simple_roots(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let n = methods::child(c, receiver, "cartan_type", "rank", vec![])?;
    let end = crate::raw_ops::binary(c, crate::Arith::Add, &n, &Value::int(1))?;
    let end = c.host.index_integer(&end)?;
    let mut entries = Vec::new();
    let mut i = bela_core::Integer::Small(1);
    while i < end {
        // Resolve the child anew: rank/simple_root callbacks may replace it.
        let root = methods::child(
            c,
            receiver,
            "cartan_type",
            "simple_root",
            vec![Value::Int(i.clone())],
        )?;
        entries.try_reserve(1).map_err(|_| Error::Memory)?;
        entries.push((Value::Int(i.clone()), root));
        i = i.add(&bela_core::Integer::Small(1));
    }
    Ok(Value::Dict(entries))
}
fn add_simple(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let roots = methods::call(c, &a.value(0), "simple_roots", vec![])?;
    let first = a.value(1);
    let second = a.value(2);
    for root in [&first, &second] {
        let length = Value::int_u64(c.host.sequence_len(&roots)? as u64);
        if c.truthy(&c.host.rich_compare(">", root, &length)?)? {
            return Err(
                Error::InvalidArgument("You've used a root that doesn't exist!".into()).into(),
            );
        }
    }
    let left = c.host.item_object(c, &roots, &first)?;
    let right = c.host.item_object(c, &roots, &second)?;
    crate::container_protocol::zip_map(c, &left, &right, |x, y| {
        crate::raw_ops::binary(c, crate::Arith::Add, &x, &y)
    })
}
pub static SIMPLE_ROOTS: Op = Op::method(
    "RootSystem.simple_roots",
    "sympy.liealgebras.root_system.RootSystem.simple_roots",
    "RootSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| simple_roots(c, &a.value(0)),
)
.borrow_objects();
pub static ADD_SIMPLE: Op = Op::method(
    "RootSystem.add_simple_roots",
    "sympy.liealgebras.root_system.RootSystem.add_simple_roots",
    "RootSystem",
    &[
        pos("self", Ty::Any),
        pos("root1", Ty::Any),
        pos("root2", Ty::Any),
    ],
    Ty::Any,
    add_simple,
)
.borrow_objects();

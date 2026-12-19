//! Positive-root families over live general objects and retained row identity.
use crate::{Arith, Ctx, Op, Result, Ty, Value, method_dispatch as methods, op::pos};
use bela_core::Integer;
use bela_liealgebras::Series;
fn push(entries: &mut Vec<(Value, Value)>, value: Value) -> Result<()> {
    entries
        .try_reserve(1)
        .map_err(|_| crate::NativeError::Memory)?;
    entries.push((Value::int_u64(entries.len() as u64 + 1), value));
    Ok(())
}
fn roots(c: &Ctx<'_>, receiver: &Value, series: Series) -> Result<Value> {
    let n = crate::object::attr::get(c, receiver, "n")?;
    let outer = if series == Series::A {
        n.clone()
    } else {
        crate::raw_ops::binary(c, Arith::Sub, &n, &Value::int(1))?
    };
    let end = c.host.index_integer(&outer)?;
    let mut entries = Vec::new();
    let mut i = Integer::Small(0);
    while i < end {
        // The rank expression is evaluated per inner range, as in Source.
        let stop = if series == Series::A {
            crate::raw_ops::binary(c, Arith::Add, &n, &Value::int(1))?
        } else {
            n.clone()
        };
        let stop = c.host.index_integer(&stop)?;
        let mut j = i.add(&Integer::Small(1));
        while j < stop {
            let row = methods::call(
                c,
                receiver,
                "basic_root",
                vec![Value::Int(i.clone()), Value::Int(j.clone())],
            )?;
            let row = crate::object::copy::adopt_snapshot(c, c.host.adopt(&row)?)?;
            push(&mut entries, row)?;
            if series != Series::A {
                let row = methods::call(
                    c,
                    receiver,
                    "basic_root",
                    vec![Value::Int(i.clone()), Value::Int(j.clone())],
                )?;
                let row = crate::object::copy::adopt_snapshot(c, c.host.adopt(&row)?)?;
                crate::object::slot::set_item(c, &row, Value::Int(j.clone()), Value::int(1))?;
                push(&mut entries, row)?;
            }
            j = j.add(&Integer::Small(1));
        }
        i = i.add(&Integer::Small(1));
    }
    if matches!(series, Series::B | Series::C) {
        let end = c.host.index_integer(&n)?;
        let mut i = Integer::Small(0);
        while i < end {
            let row = super::lie8::repeat(c, &n)?;
            let row = crate::object::copy::adopt_snapshot(c, c.host.adopt(&row)?)?;
            crate::object::slot::set_item(
                c,
                &row,
                Value::Int(i.clone()),
                Value::int(if series == Series::C { 2 } else { 1 }),
            )?;
            push(&mut entries, row)?;
            i = i.add(&Integer::Small(1));
        }
    }
    Ok(Value::Dict(entries))
}
macro_rules! family {
    ($($op:ident,$owner:literal,$module:literal,$series:ident;)*)=>{$(
        pub static $op:Op=Op::method(concat!($owner,".positive_roots"),concat!("sympy.liealgebras.",$module,".",$owner,".positive_roots"),$owner,&[pos("self",Ty::Any)],Ty::Any,
            |c,a|roots(c,&a.value(0),Series::$series)).borrow_objects();
    )*}
}
family! {
    A_POSITIVE,"TypeA","type_a",A;
    B_POSITIVE,"TypeB","type_b",B;
    C_POSITIVE,"TypeC","type_c",C;
    D_POSITIVE,"TypeD","type_d",D;
}

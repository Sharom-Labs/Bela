//! Retained quantum sequence shapes over the shared indexing primitive.
use crate::{Op, Ty, Value, op::pos};

macro_rules! density_item {
    ($($id:ident, $method:literal, $position:expr;)*) => {$ (
        pub static $id: Op = Op::method(
            concat!("Density.", $method),
            concat!("sympy.physics.quantum.density.Density.", $method),
            "Density", &[pos("self", Ty::Any), pos("index", Ty::Any)], Ty::Any,
            |c, a| {
                let args = c.host.borrow_attr(&a.value(0), "args")?;
                let pair = c.host.item_object(c, &args, &a.value(1))?;
                c.host.item_object(c, &pair, &Value::int($position))
            },
        ).borrow_objects();
    )*};
}
density_item! {
    DENSITY_GET_STATE, "get_state", 0;
    DENSITY_GET_PROB, "get_prob", 1;
}

pub static KMP_TABLE: Op = Op::function(
    "kmp_table",
    "sympy.physics.quantum.circuitutils.kmp_table",
    &[pos("word", Ty::Any)],
    Ty::Any,
    |c, a| {
        let word = a.value(0);
        if let Some(items) = c.host.scalar_sequence(&word)? {
            // Exact builtin scalar comparisons cannot invoke code that
            // mutates this container; other inputs use the live profile below.
            let table = bela_physics::quantum::gate::circuitutils::kmp_table_by::<
                std::convert::Infallible,
            >(
                || Ok(items.len()),
                |left, right| Ok(crate::context::native_eq(&items[left], &items[right])),
            )
            .expect("infallible scalar indexing");
            return Ok(Value::List(table.into_iter().map(Value::int).collect()));
        }
        let table = bela_physics::quantum::gate::circuitutils::kmp_table_by(
            || {
                c.host
                    .sequence_len(&crate::physics_data::projection(&word)?)
            },
            |left, right| {
                let left = c.host.item_object(c, &word, &Value::int(left as i64))?;
                let right = c.host.item_object(c, &word, &Value::int(right as i64))?;
                match c.host.runtime_equal(&left, &right)? {
                    Some(equal) => c.host.truthy(&equal),
                    None => c.host.eq(&left, &right),
                }
            },
        )?;
        Ok(Value::List(table.into_iter().map(Value::int).collect()))
    },
)
.borrow_objects();

//! Compatibility fixtures construct the one general UnitSystem owner.
use crate::Value;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
pub static NEW: Op = Op::function(
    "_unit_system_new",
    "sympy_bela._runtime._unit_system_new",
    &[
        pos("base_units", Ty::Any),
        pos("units", Ty::Any),
        pos("name", Ty::Any),
        pos("descr", Ty::Any),
        pos("dimension_system", Ty::Any),
        pos("derived_units", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let spec = &super::unit_system10::CLASS;
        let class = base::global_value(
            c,
            spec.module,
            spec.name,
            Value::ClassIdentity(spec.identity()),
        )?;
        base::construct(
            c,
            &class,
            (0..6).map(|index| a.value(index)).collect(),
            vec![],
        )
    },
)
.borrow_objects();
pub static DIMENSION_SYSTEM: Op = Op::method(
    "UnitSystem.get_dimension_system",
    "sympy.physics.units.unitsystem.UnitSystem.get_dimension_system",
    "UnitSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(0), "_dimension_system"),
)
.borrow_objects()
.runtime_class("sympy.physics.units.unitsystem", "UnitSystem");

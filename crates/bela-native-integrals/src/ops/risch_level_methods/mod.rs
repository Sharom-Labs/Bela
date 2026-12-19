//! Public Risch tower methods reuse the owned tower kernels.
use super::risch_tower;
use crate::{Op, Ty, op::pos};
macro_rules! level {
    ($id:ident,$name:literal,$kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("DifferentialExtension.", $name),
            concat!("sympy.integrals.risch.DifferentialExtension.", $name),
            "DifferentialExtension",
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| (risch_tower::$kernel.kernel)(c, a),
        )
        .borrow_objects();
    };
}
level!(INCREMENT, "increment_level", INCREMENT);
level!(DECREMENT, "decrement_level", DECREMENT);
pub static INDICES: Op = Op::method(
    "DifferentialExtension.indices",
    "sympy.integrals.risch.DifferentialExtension.indices",
    "DifferentialExtension",
    &[pos("self", Ty::Any), pos("extension", Ty::Any)],
    Ty::Any,
    |c, a| (risch_tower::INDICES.kernel)(c, a),
)
.borrow_objects();

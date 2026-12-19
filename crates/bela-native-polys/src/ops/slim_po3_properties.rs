//! Direct property getter entry points for the source parent views.
//! These reuse the same class-property kernels as the general object protocol;
//! the adapter still uses genuine Python data descriptors for normal lookup.
use crate::Op;
use crate::op::{Ty, pos};
use crate::ops::polys::ring_general14;

macro_rules! getter {
    ($id:ident, $name:literal, $body:path) => {
        getter!($id, $name, $body, None);
    };
    ($id:ident, $name:literal, $body:path, $program:expr) => {
        pub static $id: Op = {
            let mut op = Op::function(
                concat!("_slim_po3_PolyRing.", $name),
                concat!("sympy_bela._runtime.PolyRing.", $name),
                &[pos("self", Ty::Any)],
                Ty::Any,
                |c, a| $body(c, &a.value(0)),
            )
            .borrow_objects();
            op.object_program = $program;
            op
        };
    };
}
getter!(
    ZERO,
    "zero",
    ring_general14::zero,
    Some(&ring_general14::ZERO_PROGRAM)
);
getter!(
    ONE,
    "one",
    ring_general14::one,
    Some(&ring_general14::ONE_PROGRAM)
);
getter!(UNIVARIATE, "is_univariate", ring_general14::is_univariate);
getter!(
    MULTIVARIATE,
    "is_multivariate",
    ring_general14::is_multivariate
);
crate::register_ops! { ZERO, ONE, UNIVARIATE, MULTIVARIATE }

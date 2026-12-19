//! Source DMP unary/power descriptors over the real polynomial methods.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static DMP_DUNDER_NEG: Op = Op::method(
    "DMP.__neg__",
    "sympy.polys.polyclasses.DMP.__neg__",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "neg", vec![]),
)
.borrow_objects();
pub static DMP_DUNDER_POW: Op = Op::method(
    "DMP.__pow__",
    "sympy.polys.polyclasses.DMP.__pow__",
    "DMP",
    &[pos("f", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "pow", vec![a.value(1)]),
)
.borrow_objects();

crate::register_ops! { DMP_DUNDER_NEG, DMP_DUNDER_POW }

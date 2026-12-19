//! Gaussian scalar protocols inherited from object, not extra mathematics.
use crate::op::{Ty, posonly};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Op, Value};

macro_rules! unordered {
    ($id:ident, $name:literal) => {
        pub static $id: Op = Op::method(
            concat!("GaussianElement.", $name),
            concat!(
                "sympy.polys.domains.gaussiandomains.GaussianElement.",
                $name
            ),
            "GaussianElement",
            &[posonly("self", Ty::Any), posonly("value", Ty::Any)],
            Ty::Any,
            |_, _| Ok(Value::NotImplemented),
        )
        .borrow_objects()
        .object_slot();
    };
}
unordered!(LE, "__le__");
unordered!(GE, "__ge__");

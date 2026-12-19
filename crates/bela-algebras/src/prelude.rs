//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::quaternion::QuaternionContext;
pub(crate) use crate::quaternion::QuaternionContextInternal;
pub use crate::quaternion::arith::QuaternionArithContext;
pub(crate) use crate::quaternion::arith::QuaternionArithContextInternal;
pub use crate::quaternion::euler::QuaternionEulerContext;
pub use crate::quaternion::funcs::QuaternionFuncsContext;
pub(crate) use crate::quaternion::funcs::QuaternionFuncsContextInternal;
pub use crate::quaternion::rotations::QuaternionRotationsContext;

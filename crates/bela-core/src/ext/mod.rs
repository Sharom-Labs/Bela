//! Extension points: the heads and behaviour of classes defined outside the
//! kernel (`docs/design/core-architecture.md`, section 3).
//!
//! A family of classes (physical units, control systems, ...) gets a
//! [`FamilyId`]; each class is an [`ExtHead`] (`Compound::Ext`) carrying the
//! family, the class's index in it and the static flags hot paths need. The
//! family's behaviour is an [`ExtFamily`] trait object registered at runtime
//! by the subsystem that defines it.

pub(crate) mod required;

pub mod ask;
pub mod boolean;
pub mod by_name;
pub mod certified_finite;
pub mod certified_sign;
mod class_id;
pub mod codegen_functions;
pub use class_id::ClassId;
mod family;
mod head;
pub mod hyperexpand;
pub mod lifecycle;
pub mod names;
pub mod native_vector;
pub mod old_facts;
pub mod opaque;
pub mod operations;
pub mod physics_heads;
pub mod polys;
pub mod sets;
pub mod simplify;
pub mod simplify_residual;
pub mod solve;
pub mod special_functions;
pub mod sympify;

pub use family::{CountOps, ExtFamily, ShapeAttr, family, flagged, head, postprocessor, register};
pub use head::{ExtHead, FamilyId, families, flags};
pub use names::func_name;
pub use opaque::{OpaqueExt, POW_IS_NONE, opaque_flags};

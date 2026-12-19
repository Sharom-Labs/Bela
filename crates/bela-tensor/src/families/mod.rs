//! The tensor classes as extension families of the kernel (`crate::ext`):
//! each [`ArrClass`] a head of family `ARR_EXPR`, each [`TensClass`] a head
//! of family `TENS`, their indices the classes' discriminants, and the
//! behaviour the kernel asks of them.
//!
//! [`ArrClass`]: super::array_expr::ArrClass
//! [`TensClass`]: super::tens::TensClass
#[allow(unused_imports)]
use crate::prelude::*;

mod arr_expr;
mod tens;

pub(super) use arr_expr::ArrExprFamily;
pub(super) use tens::TensFamily;

#[cfg(test)]
mod tests;

//! Matrix adapter policies over the existing matrix/polytools engines.
//! Python views and C values use these operations without a second state model.
pub mod analytic;
pub mod creation;
pub mod dense;
pub mod elimination;
mod explicit;
pub mod expressions;
pub mod kind;
pub mod protocol;
mod sparse;

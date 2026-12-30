//! Bela files: expressions and polynomials as bytes that every later release
//! can read.
//!
//! A file is a table of nodes, children before parents, so that shared parts
//! are stored once and nothing here is recursive. Reading never runs code
//! that a file brings, and never calls a constructor that evaluates.

mod catalogue;
mod checksum;
#[cfg(test)]
mod damage_tests;
mod encode;
mod error;
mod facts;
mod header;
mod keys;
mod limits;
mod numbers;
mod polynomials;
mod primitives;
mod reader;
mod shapes;
mod value;
mod writer;

pub use error::{Error, Result};
pub use reader::read;
pub use value::{Entries, Matrix, Value, Values};
pub use writer::write;

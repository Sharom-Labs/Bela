//! Bela files: expressions and polynomials as bytes that every later release
//! can read.
//!
//! A file is a table of nodes, children before parents, so that shared parts
//! are stored once and nothing here is recursive. Reading never runs code
//! that a file brings, and never calls a constructor that evaluates. The
//! engine evaluates a little by itself to compare `Subs` objects, and only
//! those where it stays little are accepted. For that, the whole engine must
//! be installed (`bela_engine::install_all`).

mod catalogue;
mod checksum;
#[cfg(test)]
mod damage_tests;
mod encode;
mod error;
mod facts;
mod header;
mod keys;
#[cfg(test)]
mod limit_tests;
mod limits;
mod numbers;
mod polynomials;
mod primitives;
mod reader;
mod renaming;
mod shapes;
mod standard_order;
mod value;
mod writer;

pub use error::{Error, Result};
pub use limits::CONTAINERS;
pub use reader::read;
pub use value::{Entries, Matrix, Shared, Value, Values};
pub use writer::write;

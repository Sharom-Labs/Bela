//! Typed array storage and borrowed owner codecs, shared by operations and adapters.
pub use bela_native_base::*;
pub mod arrays;
pub mod indexed;
pub mod owner;
pub use owner::{ARRAY, SNAPSHOT, array_of, value};

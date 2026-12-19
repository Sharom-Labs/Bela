//! The `IPolys` methods: SymPy's signature, the argument kinds and the
//! result shape of each (see the module above).

use super::Out::*;
use super::call;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::OnceLock;

#[path = "methods/arithmetic.rs"]
pub mod arithmetic;
#[path = "methods/calculus.rs"]
pub mod calculus;
#[path = "methods/domains.rs"]
pub mod domains;
#[path = "methods/factorization.rs"]
pub mod factorization;
#[path = "methods/gcd.rs"]
pub mod gcd;
#[path = "methods/representation.rs"]
pub mod representation;
#[path = "methods/root_isolation.rs"]
pub mod root_isolation;
#[path = "methods/special_polynomials.rs"]
pub mod special_polynomials;
#[path = "methods/square_free.rs"]
pub mod square_free;
#[path = "methods/transforms.rs"]
pub mod transforms;

pub use arithmetic::*;
pub use calculus::*;
pub use domains::*;
pub use factorization::*;
pub use gcd::*;
pub use representation::*;
pub use root_isolation::*;
pub use special_polynomials::*;
pub use square_free::*;
pub use transforms::*;

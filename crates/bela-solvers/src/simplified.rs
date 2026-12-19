//! `simplify(e)` with the default options: `solve` and `checksol` simplify
//! the same candidate values and checks again and again
//! (`_is_special_case_of` in `dsolve` solves for the constants of every
//! pair of solutions, each check substituting the same values). `simplify`
//! remembers its answers (see `build::simplify`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplifiedContextInternal {
    /// `simplify(e)` (default options).
    fn simplified(&self, e: &Expr) -> Result<Expr>;
}

impl SimplifiedContextInternal for crate::Context {
    fn simplified(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, Default::default())
    }
}

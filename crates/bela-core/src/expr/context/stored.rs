//! Sums and products as a file holds them.

use super::*;
use crate::error::{Error, Result};

impl Context {
    /// The sum (or product) of `args`, not evaluated: with `standard` in the
    /// standard order, whatever order `args` have, otherwise in exactly the
    /// order given, which gives the standard one if it is the same.
    ///
    /// Whether it is the same is looked at within `steps`, which the calls
    /// for one file share. When they run out, the order counts as another.
    ///
    /// Nodes of all other classes keep their arguments as given, and need
    /// nothing but [`Context::intern`].
    pub fn stored_assoc(
        &self,
        product: bool,
        mut args: Vec<Expr>,
        standard: bool,
        steps: &mut u64,
    ) -> Result<Expr> {
        for a in &args {
            self.check_owned(a)?;
        }
        if args.len() < 2 {
            return Err(Error::InvalidArgument(
                "a sum or product needs at least 2 arguments".into(),
            ));
        }
        if !standard && crate::order::in_standard_order(&args, product, steps) != Some(true) {
            let args = args.into();
            return Ok(self.intern_ordered(if product {
                Node::Mul(args)
            } else {
                Node::Add(args)
            }));
        }
        // Equal arguments that are different objects keep their order.
        if !product || !args.iter().any(Expr::maybe_nc) {
            args.sort();
        }
        let e = if product {
            self.raw_mul(args)
        } else {
            self.raw_add(args)
        };
        // As the evaluating constructor records it.
        Ok(self.evaluated_assoc(e))
    }
}

#[cfg(test)]
mod tests;

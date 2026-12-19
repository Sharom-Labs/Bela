//! The first yield of the set iterators, without materializing infinite sets.
use super::set_kind;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IterContext {
    /// `next(iter(s), None)`, in the source set's iteration order.
    fn sets_set_first(&self, s: &Expr) -> Result<Option<Expr>>;
}

impl IterContext for crate::Context {
    fn sets_set_first(&self, s: &Expr) -> Result<Option<Expr>> {
        crate::install();
        match set_kind(s) {
            Some(Compound::Naturals) => Ok(Some(self.one())),
            Some(Compound::Naturals0 | Compound::Integers) => Ok(Some(self.zero())),
            Some(Compound::ConditionSet) => {
                Err(Error::Type("'ConditionSet' object is not iterable".into()))
            }
            Some(Compound::ImageSet | Compound::ProductSet) => {
                let image = set_kind(s) == Some(Compound::ImageSet);
                let bases = if image { &s.args()[1..] } else { s.args() };
                let mut values = Vec::with_capacity(bases.len());
                for base in bases {
                    match self.set_first(base)? {
                        Some(value) => values.push(value),
                        None => return Ok(None),
                    }
                }
                let value = if image {
                    self.lambda_call(&s.args()[0], &values)?
                } else {
                    self.tuple(&values)?
                };
                Ok(Some(value))
            }
            Some(Compound::Union) => {
                for part in s.args() {
                    if let Some(value) = self.set_first(part)? {
                        return Ok(Some(value));
                    }
                }
                Ok(None)
            }
            _ => Ok(self.set_elements(s)?.into_iter().next()),
        }
    }
}

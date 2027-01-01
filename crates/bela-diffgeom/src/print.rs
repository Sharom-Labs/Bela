//! The `str` forms of the classes that print otherwise than as
//! `ClassName(args)`: systems by name, base fields by coordinate name.

use super::coordsys::str_name;
use super::util::{as_index, tuple_items};
use super::{Dg, Role};
use crate::error::Result;
use crate::expr::{Expr, Node};

impl Dg<'_> {
    /// The name of the coordinate of a base field.
    fn coord_name(&self, field: &Expr) -> Result<String> {
        let Some(names) = field.args()[0].args().get(2) else {
            return Err(crate::Error::Type(
                "the first argument of a base field must be a coordinate system".into(),
            ));
        };
        let syms = tuple_items(names)?;
        let index = &field.args()[1];
        let i = match index.as_number() {
            Some(crate::Number::Integer(integer)) if integer.is_negative() => {
                let signed = integer
                    .to_i64()
                    .ok_or_else(|| crate::Error::Index("tuple index out of range".into()))?;
                let normalized = syms.len() as i128 + signed as i128;
                usize::try_from(normalized)
                    .map_err(|_| crate::Error::Index("tuple index out of range".into()))?
            }
            _ => as_index(index)?,
        };
        Ok(match syms.get(i).map(Expr::node) {
            Some(Node::Symbol(s)) => s.name().to_string(),
            _ => String::new(),
        })
    }

    /// `str(e)` for a node of this module; `print` prints an argument
    /// (with the printer's settings). `None` for the classes printed as
    /// `ClassName(args)`.
    pub fn str(&self, e: &Expr, print: &dyn Fn(&Expr) -> Result<String>) -> Result<Option<String>> {
        Ok(Some(match self.role(e) {
            Some(Role::Manifold | Role::Patch | Role::CoordSystem) => str_name(&e.args()[0])?,
            Some(Role::BaseScalarField) => self.coord_name(e)?,
            Some(Role::BaseVectorField) => format!("e_{}", self.coord_name(e)?),
            Some(Role::Differential) => {
                let f = &e.args()[0];
                if self.role(f).is_some_and(Role::is_coord_field) {
                    format!("d{}", self.coord_name(f)?)
                } else {
                    format!("d({})", print(f)?)
                }
            }
            _ => return Ok(None),
        }))
    }
}

//! Categories: a name, a class of objects and the diagrams known to
//! commute. Hom-sets and the class of all morphisms aren't modelled (nor
//! are they in SymPy).

use super::{Cat, Role};
use crate::opaque::OpaqueClass;
use crate::{Error, Expr, Result};

impl Cat<'_> {
    /// `Category(name, objects, commutative_diagrams)`, of `class`: the
    /// objects are wrapped in a `Class` unless they are one.
    pub fn category(
        &self,
        class: &OpaqueClass,
        name: &Expr,
        objects: &Expr,
        diagrams: Vec<Expr>,
    ) -> Result<Expr> {
        let objects = if self.is_class(objects) {
            objects.clone()
        } else {
            self.class_of(objects)?
        };
        let diagrams = self.ctx.finite_set(diagrams, true)?;
        self.ctx.opaque(class, &[name.clone(), objects, diagrams])
    }

    /// A category name, which may not be empty.
    pub fn category_name(&self, name: &str) -> Result<Expr> {
        if name.is_empty() {
            return Err(Error::InvalidArgument(
                "A Category cannot have an empty name.".into(),
            ));
        }
        Ok(self.ctx.str_atom(name))
    }

    /// `Class(objects)`.
    pub fn class_of(&self, objects: &Expr) -> Result<Expr> {
        self.ctx
            .opaque(&self.cls.class, std::slice::from_ref(objects))
    }

    fn is_class(&self, e: &Expr) -> bool {
        matches!(e.node(), crate::Node::Opaque(c, _) if *c == self.cls.class)
    }

    pub fn is_category(&self, e: &Expr) -> bool {
        self.role(e) == Some(Role::Category)
    }
}

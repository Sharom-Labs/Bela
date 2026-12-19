//! The `str` forms SymPy gives objects, identities, named morphisms and
//! categories (the other classes print as their arguments).

use super::{Cat, Role};
use crate::{Expr, Node};

impl Cat<'_> {
    /// `str(e)` for the classes with a form of their own; `None` for the
    /// others.
    pub fn str(&self, e: &Expr) -> Option<String> {
        if let Node::Symbol(s) = e.node() {
            return Some(format!("Object(\"{}\")", s.name()));
        }
        let args = e.args();
        let name = |i: usize| match args.get(i).map(Expr::node) {
            Some(Node::Str(s)) => s.to_string(),
            _ => String::new(),
        };
        match self.role(e)? {
            Role::Identity => Some(format!("IdentityMorphism({})", args[0])),
            Role::Named => Some(format!(
                "NamedMorphism({}, {}, \"{}\")",
                args[0],
                args[1],
                name(2)
            )),
            Role::Category => Some(format!("Category(\"{}\")", name(0))),
            _ => None,
        }
    }
}

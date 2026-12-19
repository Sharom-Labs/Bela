//! Morphisms: identities, named morphisms and composites.
//!
//! An `IdentityMorphism` is a node over its object, a `NamedMorphism` one
//! over its domain, codomain and name (a `Str`), and a
//! `CompositeMorphism` one over the `Tuple` of its components, first
//! applied first. Composites are kept flat and without identities.

use super::{Cat, Role};
use crate::opaque::OpaqueClass;
use crate::{Error, Expr, Node, Result};

impl Cat<'_> {
    pub fn is_morphism(&self, e: &Expr) -> bool {
        self.role(e).is_some_and(Role::is_morphism)
    }

    fn require_morphism(&self, e: &Expr) -> Result<Role> {
        match self.role(e) {
            Some(r) if r.is_morphism() => Ok(r),
            _ => Err(Error::Type(format!("{e} is not a morphism"))),
        }
    }

    /// The components of a composite (empty for any other morphism).
    pub fn components<'e>(&self, e: &'e Expr) -> &'e [Expr] {
        match self.role(e) {
            Some(Role::Composite) => e.args()[0].args(),
            _ => &[],
        }
    }

    pub fn domain(&self, e: &Expr) -> Result<Expr> {
        match self.require_morphism(e)? {
            Role::Composite => self.domain(&self.components(e)[0]),
            _ => Ok(e.args()[0].clone()),
        }
    }

    pub fn codomain(&self, e: &Expr) -> Result<Expr> {
        match self.require_morphism(e)? {
            Role::Identity => Ok(e.args()[0].clone()),
            Role::Composite => self.codomain(self.components(e).last().unwrap()),
            _ => Ok(e.args()[1].clone()),
        }
    }

    /// The name of a named morphism.
    pub fn name<'e>(&self, e: &'e Expr) -> Result<&'e str> {
        match (self.role(e), e.args().get(2).map(Expr::node)) {
            (Some(Role::Named), Some(Node::Str(s))) => Ok(s),
            _ => Err(Error::Attribute(format!("{e} has no name"))),
        }
    }

    /// `IdentityMorphism(domain)`, of `class` (by default the registered
    /// one).
    pub fn identity(&self, class: Option<&OpaqueClass>, domain: &Expr) -> Result<Expr> {
        let class = class.unwrap_or(&self.cls.identity);
        self.ctx.opaque(class, std::slice::from_ref(domain))
    }

    /// `NamedMorphism(domain, codomain, name)`.
    pub fn named(
        &self,
        class: Option<&OpaqueClass>,
        domain: &Expr,
        codomain: &Expr,
        name: &Expr,
    ) -> Result<Expr> {
        let class = class.unwrap_or(&self.cls.named);
        self.ctx
            .opaque(class, &[domain.clone(), codomain.clone(), name.clone()])
    }

    /// A named morphism with the name `name`, which may not be empty.
    pub fn named_str(&self, domain: &Expr, codomain: &Expr, name: &str) -> Result<Expr> {
        if name.is_empty() {
            return Err(Error::InvalidArgument(
                "Empty morphism names not allowed.".into(),
            ));
        }
        self.named(None, domain, codomain, &self.ctx.str_atom(name))
    }

    /// `CompositeMorphism(*components)`: the components (applied first to
    /// last) must compose; nested composites are flattened and identities
    /// dropped. A single remaining morphism is returned as it is, and so is
    /// the first component when only identities were given.
    pub fn composite(&self, class: Option<&OpaqueClass>, components: &[Expr]) -> Result<Expr> {
        let Some(last) = components.last() else {
            return Err(Error::Index("tuple index out of range".into()));
        };
        let mut flat = Vec::new();
        for pair in components.windows(2) {
            let (current, following) = (&pair[0], &pair[1]);
            if !self.is_morphism(current) || !self.is_morphism(following) {
                return Err(Error::Type("All components must be morphisms.".into()));
            }
            if self.codomain(current)? != self.domain(following)? {
                return Err(Error::InvalidArgument("Uncomposable morphisms.".into()));
            }
            self.push_component(&mut flat, current);
        }
        self.push_component(&mut flat, last);
        match flat.len() {
            0 => Ok(components[0].clone()),
            1 => Ok(flat.pop().unwrap()),
            _ => {
                let class = class.unwrap_or(&self.cls.composite);
                self.ctx.opaque(class, &[self.ctx.tuple(&flat)?])
            }
        }
    }

    fn push_component(&self, flat: &mut Vec<Expr>, m: &Expr) {
        match self.role(m) {
            Some(Role::Composite) => flat.extend(self.components(m).iter().cloned()),
            Some(Role::Identity) => {}
            _ => flat.push(m.clone()),
        }
    }

    /// `second * first` (`second.compose(first)`): `first`, then `second`.
    pub fn compose(&self, second: &Expr, first: &Expr) -> Result<Expr> {
        self.composite(None, &[first.clone(), second.clone()])
    }

    /// `m.flatten(name)`: a named morphism with the ends of `m`.
    pub fn flatten(&self, m: &Expr, name: &str) -> Result<Expr> {
        self.named_str(&self.domain(m)?, &self.codomain(m)?, name)
    }

    /// The number of components of a morphism (1 unless composite).
    pub fn length(&self, m: &Expr) -> usize {
        match self.role(m) {
            Some(Role::Composite) => self.components(m).len(),
            _ => 1,
        }
    }
}

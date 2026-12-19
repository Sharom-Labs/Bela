//! Which user class is which: the registry of the `sympy.categories`
//! classes, and [`Cat`], the context the operations run in.

use std::collections::HashMap;

use crate::opaque::OpaqueClass;
use crate::{Context, Expr, Node};

/// The part a class plays. A subclass plays its base class's part.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Role {
    /// `Morphism` itself, or a subclass of none of the others: its domain
    /// and codomain are its first two arguments.
    Morphism,
    Identity,
    Named,
    Composite,
    Category,
    Diagram,
}

impl Role {
    pub fn is_morphism(self) -> bool {
        matches!(
            self,
            Role::Morphism | Role::Identity | Role::Named | Role::Composite
        )
    }
}

/// The classes the core builds instances of, and the part of every class
/// registered so far.
#[derive(Clone)]
pub struct Classes {
    pub identity: OpaqueClass,
    pub named: OpaqueClass,
    pub composite: OpaqueClass,
    pub diagram: OpaqueClass,
    /// `sympy.containers.Dict`.
    pub dict: OpaqueClass,
    /// `sympy.categories.baseclasses.Class`.
    pub class: OpaqueClass,
    roles: HashMap<u64, Role>,
}

impl Classes {
    pub fn new(
        identity: OpaqueClass,
        named: OpaqueClass,
        composite: OpaqueClass,
        diagram: OpaqueClass,
        dict: OpaqueClass,
        class: OpaqueClass,
    ) -> Classes {
        let mut roles = HashMap::new();
        roles.insert(identity.id(), Role::Identity);
        roles.insert(named.id(), Role::Named);
        roles.insert(composite.id(), Role::Composite);
        roles.insert(diagram.id(), Role::Diagram);
        Classes {
            identity,
            named,
            composite,
            diagram,
            dict,
            class,
            roles,
        }
    }

    /// Record the part of `class` (a subclass, or `Morphism`, `Category`).
    pub fn add_role(&mut self, class: &OpaqueClass, role: Role) {
        self.roles.insert(class.id(), role);
    }

    /// The part of the class of `e`, if it is one of these classes.
    pub fn role(&self, e: &Expr) -> Option<Role> {
        match e.node() {
            Node::Opaque(c, _) => self.roles.get(&c.id()).copied(),
            _ => None,
        }
    }

    /// The part `class` plays, if it is registered.
    pub fn role_of(&self, class: &OpaqueClass) -> Option<Role> {
        self.roles.get(&class.id()).copied()
    }
}

/// The context of the category operations: the expression context and the
/// class registry.
#[derive(Clone, Copy)]
pub struct Cat<'a> {
    pub ctx: &'a Context,
    pub cls: &'a Classes,
}

impl<'a> Cat<'a> {
    pub fn new(ctx: &'a Context, cls: &'a Classes) -> Cat<'a> {
        Cat { ctx, cls }
    }

    pub fn role(&self, e: &Expr) -> Option<Role> {
        self.cls.role(e)
    }
}

//! SymPy's `sympy.diffgeom`: manifolds, patches and coordinate systems,
//! scalar, vector and form fields on them, their products and
//! derivatives, integral curves, and the curvature of a metric.
//!
//! The classes are user classes of the Python layer (opaque nodes to the
//! core): the bindings register each class under its [`Role`] in a
//! [`Classes`] table, so this module can recognise the nodes and build new
//! ones. The arguments of each node are SymPy's:
//!
//! - `Manifold(Str(name), dim)`, `Patch(Str(name), manifold)`,
//!   `CoordSystem(Str(name), patch, Tuple(symbols), Dict(relations))`,
//!   with the relations keyed by `Tuple(Str, Str)` and valued
//!   `Tuple(Tuple(symbols), Tuple(exprs))`;
//! - `Point(coord_sys, ImmutableDenseMatrix(coords))`, retaining the
//!   source's row/column shape (older tuple nodes remain readable);
//! - `BaseScalarField(coord_sys, index)`, `BaseVectorField(coord_sys,
//!   index)`, `Commutator(v1, v2)`, `Differential(form)`,
//!   `TensorProduct(*fields)`, `WedgeProduct(*fields)`,
//!   `LieDerivative(v, expr)`, `BaseCovarDerivativeOp(coord_sys, index,
//!   christoffel)` and `CovarDerivativeOp(wrt, christoffel)`, the
//!   Christoffel symbols an `ImmutableDenseNDimArray(Tuple(flat),
//!   Tuple(shape))`;
//! - a `CoordinateSymbol` is a symbol of its own class keyed by
//!   `Tuple(coord_sys, index)`.
//!
//! The submodules follow the concepts: [`coordsys`] (systems and their
//! transformations, [`inverse`] solving a transformation backwards),
//! [`fields`] (applying base fields, [`rcall`]), [`forms`] (differentials
//! and commutators), [`products`], [`orders`], [`derivatives`],
//! [`curves`], [`metric`] and [`print`].

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;

pub mod coordsys;
pub mod curves;
pub mod derivatives;
pub mod fields;
pub mod forms;
pub mod inverse;
pub mod metric;
pub mod orders;
pub mod print;
pub mod products;
pub mod rcall;
pub mod rn;
mod util;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::opaque::OpaqueClass;

/// What a registered class is, for this module.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Role {
    Manifold,
    Patch,
    CoordSystem,
    CoordinateSymbol,
    Point,
    BaseScalarField,
    BaseVectorField,
    Commutator,
    Differential,
    TensorProduct,
    WedgeProduct,
    LieDerivative,
    BaseCovarDerivativeOp,
    CovarDerivativeOp,
    /// SymPy's `Dict`, which holds the relations of a coordinate system.
    Dict,
}

impl Role {
    /// The role of a class name (`"BaseScalarField"`, ...).
    pub fn from_name(name: &str) -> Option<Role> {
        use Role::*;
        Some(match name {
            "Manifold" => Manifold,
            "Patch" => Patch,
            "CoordSystem" => CoordSystem,
            "CoordinateSymbol" => CoordinateSymbol,
            "Point" => Point,
            "BaseScalarField" => BaseScalarField,
            "BaseVectorField" => BaseVectorField,
            "Commutator" => Commutator,
            "Differential" => Differential,
            "TensorProduct" => TensorProduct,
            "WedgeProduct" => WedgeProduct,
            "LieDerivative" => LieDerivative,
            "BaseCovarDerivativeOp" => BaseCovarDerivativeOp,
            "CovarDerivativeOp" => CovarDerivativeOp,
            "Dict" => Dict,
            _ => return None,
        })
    }

    /// Whether instances are callable (the class defines `__call__`).
    pub fn is_callable(self) -> bool {
        use Role::*;
        matches!(
            self,
            BaseScalarField
                | BaseVectorField
                | Commutator
                | Differential
                | TensorProduct
                | WedgeProduct
                | LieDerivative
                | BaseCovarDerivativeOp
                | CovarDerivativeOp
        )
    }

    /// Whether the class is a `TensorProduct` (a `WedgeProduct` is one).
    pub fn is_tensor_product(self) -> bool {
        matches!(self, Role::TensorProduct | Role::WedgeProduct)
    }

    /// Whether the class is a field of one coordinate (SymPy's base
    /// scalar and vector fields).
    pub fn is_coord_field(self) -> bool {
        matches!(self, Role::BaseScalarField | Role::BaseVectorField)
    }
}

/// The registered classes: the role of each class (a subclass has its
/// base's role), and the class new nodes of each role are built with.
#[derive(Clone, Default)]
pub struct Classes {
    roles: HashMap<u64, Role>,
    base: HashMap<Role, OpaqueClass>,
}

impl Classes {
    /// Register `class` under `role`; the first class registered for a role
    /// is the one new nodes get.
    pub fn register(&mut self, role: Role, class: OpaqueClass) {
        self.roles.insert(class.id(), role);
        self.base.entry(role).or_insert(class);
    }

    /// PRIVATE_FUNCTIONS: replace a dependency's construction owner while
    /// retaining previously registered mathematical-node aliases. In particular,
    /// a hosted Dict keeps its existing mapping state and printer callbacks.
    pub fn register_factory(&mut self, role: Role, class: OpaqueClass) {
        self.roles.insert(class.id(), role);
        self.base.insert(role, class);
    }

    /// The role of a class, if it is registered.
    pub fn role_of_class(&self, class: &OpaqueClass) -> Option<Role> {
        self.roles.get(&class.id()).copied()
    }

    /// The role of the class of `e`.
    pub fn role(&self, e: &Expr) -> Option<Role> {
        match e.node() {
            Node::Opaque(c, _) => self.role_of_class(c),
            Node::Symbol(s) => self.role_of_class(s.subclass()?),
            _ => None,
        }
    }

    /// The class new nodes of `role` are built with.
    pub fn class(&self, role: Role) -> Result<&OpaqueClass> {
        self.base.get(&role).ok_or_else(|| {
            Error::Unsupported(format!("the diffgeom class {role:?} is not registered"))
        })
    }
}

/// The context and the classes every function of this module works with.
#[derive(Clone, Copy)]
pub struct Dg<'a> {
    pub c: &'a Context,
    pub k: &'a Classes,
}

/// An argument of a call: an expression or `None` (an open slot).
pub type Slot = Option<Expr>;

/// A matrix as SymPy's `ImmutableMatrix` would hold it: rows of entries.
pub type Rows = Vec<Vec<Expr>>;

/// An N-dimensional array: the flat entries (row-major) and the shape.
pub type Array = (Vec<Expr>, Vec<usize>);

impl<'a> Dg<'a> {
    pub fn new(c: &'a Context, k: &'a Classes) -> Self {
        Dg { c, k }
    }

    /// The role of `e`, if it is a node of this module.
    pub fn role(&self, e: &Expr) -> Option<Role> {
        self.k.role(e)
    }

    pub fn is(&self, e: &Expr, role: Role) -> bool {
        self.role(e) == Some(role)
    }

    /// `role(*args)`, unevaluated (SymPy's `Basic.__new__`).
    pub fn node(&self, role: Role, args: &[Expr]) -> Result<Expr> {
        self.c.opaque(self.k.class(role)?, args)
    }

    /// `class(*args)` for a registered class, unevaluated.
    pub fn node_of(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        self.c.opaque(class, args)
    }
}

/// SymPy's `ValueError(msg)`.
pub(crate) fn value_error(msg: impl Into<String>) -> Error {
    Error::InvalidArgument(msg.into())
}

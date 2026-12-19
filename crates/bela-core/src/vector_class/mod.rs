//! The nodes of `sympy.vector` as the kernel sees them. Their heads are
//! kernel `Compound` variants (`Compound::is_vector`); this module holds
//! what kernel operations and the printers read from them without the
//! vector subsystem (classification, the parts of a coordinate system,
//! `str`/`srepr` and the printers' forms, commutativity), and the behaviour
//! the subsystem registers ([`VectorRules`](crate::ext::native_vector::VectorRules): rebuilding, `doit`, the
//! componentwise operations, the `Add` postprocessor). The subsystem itself
//! is [`crate::vector`].

pub mod print;
pub mod systems;

// Upper simplify callers keep this neutral protocol facade during prep.
pub use crate::ext::native_vector::map_components;

pub use systems::{sys_name, sys_names, sys_parent, sys_sympy_args, sys_transformation};

use crate::expr::{Compound, Expr, Node};

/// The two kinds of basis-dependent quantities.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Vector,
    Dyadic,
}

impl Family {
    /// `_add_func`.
    pub fn add(self) -> Compound {
        match self {
            Family::Vector => Compound::VectorAdd,
            Family::Dyadic => Compound::DyadicAdd,
        }
    }

    /// `_mul_func`.
    pub fn mul(self) -> Compound {
        match self {
            Family::Vector => Compound::VectorMul,
            Family::Dyadic => Compound::DyadicMul,
        }
    }

    /// `_zero_func`.
    pub fn zero(self) -> Compound {
        match self {
            Family::Vector => Compound::VectorZero,
            Family::Dyadic => Compound::DyadicZero,
        }
    }

    /// `_base_func`.
    pub fn base(self) -> Compound {
        match self {
            Family::Vector => Compound::BaseVector,
            Family::Dyadic => Compound::BaseDyadic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Family::Vector => "vectors",
            Family::Dyadic => "dyadics",
        }
    }
}

/// The vector class of `e`, if it is a node of `sympy.vector`.
pub fn class(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) if k.is_vector() => Some(*k),
        _ => None,
    }
}

pub fn is(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(c, _) if *c == k)
}

/// Whether `e` is a `CoordSys3D`.
pub fn is_coordsys(e: &Expr) -> bool {
    is(e, Compound::CoordSys3D)
}

/// Whether `e` is a `BaseScalar`.
pub fn is_base_scalar(e: &Expr) -> bool {
    is(e, Compound::BaseScalar)
}

/// Whether `e` is a `BaseVector`.
pub fn is_base_vector(e: &Expr) -> bool {
    is(e, Compound::BaseVector)
}

/// Whether `e` is a `Point`.
pub fn is_point(e: &Expr) -> bool {
    is(e, Compound::Point)
}

/// The family `e` is an instance of: `Vector` (base vectors, their sums,
/// products and zero, and `Cross`) or `Dyadic`.
pub fn family(e: &Expr) -> Option<Family> {
    match class(e)? {
        Compound::BaseVector
        | Compound::VectorAdd
        | Compound::VectorMul
        | Compound::VectorZero
        | Compound::Cross => Some(Family::Vector),
        Compound::BaseDyadic | Compound::DyadicAdd | Compound::DyadicMul | Compound::DyadicZero => {
            Some(Family::Dyadic)
        }
        _ => None,
    }
}

/// `isinstance(e, Vector)`.
pub fn is_vector(e: &Expr) -> bool {
    family(e) == Some(Family::Vector)
}

/// `isinstance(e, Dyadic)`.
pub fn is_dyadic(e: &Expr) -> bool {
    family(e) == Some(Family::Dyadic)
}

/// Whether `e` is the zero vector or dyadic.
pub fn is_zero_of(e: &Expr) -> bool {
    matches!(class(e), Some(Compound::VectorZero | Compound::DyadicZero))
}

/// The index (0, 1 or 2) of a base vector or scalar.
pub fn index_of(e: &Expr) -> usize {
    match e.args()[0].as_number() {
        Some(crate::Number::Integer(i)) => i.to_i64().unwrap_or(0) as usize,
        _ => 0,
    }
}

/// Whether `e` has components (a vector or dyadic other than `Cross`).
pub fn has_components(e: &Expr) -> bool {
    family(e).is_some() && class(e) != Some(Compound::Cross)
}

/// Whether a class has `is_commutative = True`.
pub fn commutative_class(k: Compound) -> bool {
    matches!(
        k,
        Compound::BaseScalar
            | Compound::BaseVector
            | Compound::VectorAdd
            | Compound::VectorMul
            | Compound::DyadicAdd
            | Compound::DyadicMul
    )
}

/// `e.is_number` for a vector node: never for the classes that aren't
/// expressions, nor for a base scalar.
pub fn not_a_number(k: Compound) -> bool {
    !k.is_vector_expr() || k == Compound::BaseScalar
}

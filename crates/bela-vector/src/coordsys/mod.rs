//! `CoordSys3D`: a coordinate system, located and oriented relative to a
//! parent system or given by transformation equations.
//!
//! The node is `CoordSys3D(Str(name), transformation[, parent])` as in
//! SymPy, where the transformation is `Tuple(rotation_matrix, location)`,
//! the `Str` name of a predefined system or a `Lambda`. Names of the base
//! vectors and scalars other than the defaults follow as a `Tuple` of six
//! `Str`s, which `args` leaves out. Everything else (base vectors, origin,
//! Lame coefficients, ...) is computed from the node.
//!
//! - this module: construction and the parts of the node;
//! - [`curvilinear`]: transformation equations and Lame coefficients;
//! - [`relations`]: rotation matrices, positions and maps between
//!   systems, and the systems made from a system.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod curvilinear;
pub mod relations;

pub use crate::vector_class::{
    sys_name, sys_names, sys_parent, sys_sympy_args, sys_transformation,
};

use super::{is_coordsys, is_vector, type_error, value_error};
use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::matrix_data::Matrix;
use crate::vector_class::systems::{DEFAULT_VECTORS, default_variables, str_of};

/// The arguments of `CoordSys3D(...)`, once the transformation has been
/// converted at the boundary (a `Str`, a `Lambda`, or none).
#[derive(Clone, Debug, Default)]
pub struct CoordSysSpec {
    pub name: String,
    pub transformation: Option<Expr>,
    pub parent: Option<Expr>,
    pub location: Option<Expr>,
    pub rotation: Option<Matrix>,
    pub vector_names: Option<[String; 3]>,
    pub variable_names: Option<[String; 3]>,
}

/// The kinds of transformation to the parent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransKind {
    /// A rotation and a translation (`Tuple(matrix, location)`).
    Rotation,
    /// A predefined system (`Str('spherical')`).
    Predefined,
    /// Transformation equations (`Lambda`).
    Lambda,
}

/// Whether `e` is a `Lambda` (an instance of the Python class).
pub fn is_lambda(e: &Expr) -> bool {
    crate::lambda::is_lambda(e)
}

pub(crate) fn trans_kind(t: &Expr) -> TransKind {
    match t.node() {
        Node::Str(_) => TransKind::Predefined,
        Node::Compound(Compound::Tuple, _) => TransKind::Rotation,
        _ => TransKind::Lambda,
    }
}

/// The matrix held by an `ImmutableDenseMatrix` argument node.
pub fn matrix_of(m: &Expr) -> Matrix {
    let a = m.args();
    let dim = |e: &Expr| match e.as_number() {
        Some(crate::Number::Integer(i)) => i.to_i64().unwrap_or(0) as usize,
        _ => 0,
    };
    Matrix::new(dim(&a[0]), dim(&a[1]), a[2].args().to_vec())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CoordsysContext {
    /// The `ImmutableDenseMatrix` node of a matrix.
    fn matrix_arg(&self, m: &Matrix) -> Expr;
    /// `CoordSys3D(name, transformation, parent, location,
    /// rotation_matrix, vector_names, variable_names)`.
    fn coordsys_new(&self, spec: CoordSysSpec) -> Result<Expr>;
    /// The rotation matrix of a system relative to its parent
    /// (`_parent_rotation_matrix`).
    fn parent_rotation(&self, sys: &Expr) -> Matrix;
    /// The position of the origin of a system relative to its parent's.
    fn sys_location(&self, sys: &Expr) -> Expr;
    /// `sys.origin`: the point `name.origin`, located at the system's
    /// location from the parent's origin.
    fn sys_origin(&self, sys: &Expr) -> Expr;
    /// The base vector or scalar of a system named `attr` (`C.i`, `C.x`).
    fn sys_attr(&self, sys: &Expr, attr: &str) -> Option<Expr>;
    /// `_projections`: the components of a vector along the base vectors
    /// of (the first) system it is defined in, zeros included.
    fn projections(&self, v: &Expr) -> Result<[Expr; 3]>;
}

impl CoordsysContext for crate::Context {
    fn matrix_arg(&self, m: &Matrix) -> Expr {
        crate::matrix_node::from_matrix(self, m)
    }
    fn coordsys_new(&self, spec: CoordSysSpec) -> Result<Expr> {
        let CoordSysSpec {
            name,
            transformation,
            parent,
            location,
            rotation,
            vector_names,
            variable_names,
        } = spec;
        if transformation.is_some() && (location.is_some() || rotation.is_some()) {
            return Err(value_error(
                "specify either `transformation` or `location`/`rotation_matrix`",
            ));
        }
        let rotation = rotation.unwrap_or_else(|| Matrix::eye(self, 3));
        let zero = self.vector_zero();
        let location = match &parent {
            None => zero,
            Some(p) => {
                if !is_coordsys(p) {
                    return Err(type_error("parent should be a CoordSys3D/None"));
                }
                match location {
                    None => zero,
                    Some(l) => {
                        if !is_vector(&l) {
                            return Err(type_error("location should be a Vector"));
                        }
                        if self.free_symbols(&l).iter().any(super::is_base_scalar) {
                            return Err(value_error("location should not contain BaseScalars"));
                        }
                        l
                    }
                }
            }
        };
        let transformation = match transformation {
            Some(t) => t,
            None => self.tuple_(vec![self.matrix_arg(&rotation), location]),
        };
        match trans_kind(&transformation) {
            TransKind::Predefined => {
                curvilinear::check_predefined(str_of(&transformation))?;
                if let Some(p) = &parent {
                    let one = self.one();
                    if self.lame_coefficients(p)?.iter().any(|h| *h != one) {
                        return Err(value_error(
                            "Parent for pre-defined coordinate system should be Cartesian.",
                        ));
                    }
                }
            }
            TransKind::Lambda if !is_lambda(&transformation) => {
                return Err(type_error(format!(
                    "transformation: wrong type {transformation}"
                )));
            }
            TransKind::Lambda => {
                if !self.check_orthogonality(&transformation)? {
                    return Err(value_error(
                        "The transformation equation does not create orthogonal coordinate system",
                    ));
                }
            }
            TransKind::Rotation => {}
        }
        let mut args = vec![self.str_atom(&name), transformation];
        let defaults = (DEFAULT_VECTORS, default_variables(&args[1]));
        if let Some(p) = parent {
            args.push(p);
        }
        let vectors = vector_names.unwrap_or(defaults.0.map(String::from));
        let variables = variable_names.unwrap_or(defaults.1.map(String::from));
        if vectors != defaults.0 || variables != defaults.1 {
            let names = vectors
                .iter()
                .chain(&variables)
                .map(|n| self.str_atom(n))
                .collect();
            args.push(self.tuple_(names));
        }
        Ok(self.vnode(Compound::CoordSys3D, args))
    }
    fn parent_rotation(&self, sys: &Expr) -> Matrix {
        let t = sys_transformation(sys);
        match trans_kind(t) {
            TransKind::Rotation => matrix_of(&t.args()[0]),
            _ => Matrix::eye(self, 3),
        }
    }
    fn sys_location(&self, sys: &Expr) -> Expr {
        let t = sys_transformation(sys);
        match trans_kind(t) {
            TransKind::Rotation => t.args()[1].clone(),
            _ => self.vector_zero(),
        }
    }
    fn sys_origin(&self, sys: &Expr) -> Expr {
        let name = self.str_atom(&format!("{}.origin", sys_name(sys)));
        match sys_parent(sys) {
            None => self.vnode(Compound::Point, vec![name, self.vector_zero()]),
            Some(p) => {
                let parent = self.sys_origin(p);
                self.vnode(Compound::Point, vec![name, self.sys_location(sys), parent])
            }
        }
    }
    fn sys_attr(&self, sys: &Expr, attr: &str) -> Option<Expr> {
        let (vectors, variables) = sys_names(sys);
        if let Some(i) = variables.iter().position(|n| *n == attr) {
            return Some(self.base_scalars(sys)[i].clone());
        }
        let i = vectors.iter().position(|n| *n == attr)?;
        Some(self.base_vectors(sys)[i].clone())
    }
    fn projections(&self, v: &Expr) -> Result<[Expr; 3]> {
        let systems = self.coord_systems(v);
        let Some(sys) = systems.first() else {
            return Ok([self.zero(), self.zero(), self.zero()]);
        };
        let [i, j, k] = self.base_vectors(sys);
        Ok([
            self.vec_dot(v, &i)?,
            self.vec_dot(v, &j)?,
            self.vec_dot(v, &k)?,
        ])
    }
}

//! How systems (and points) relate: the path between two of them in their
//! tree of parents, rotation matrices, the maps between their base
//! scalars, and the systems located or oriented relative to a system.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{CoordSysSpec, sys_name, sys_names, sys_parent};
use crate::error::Result;
use crate::expr::Expr;
use crate::matrix_data::Matrix;
use crate::{is_coordsys, is_point, type_error, value_error};

/// The parent of a system or point.
pub fn parent_of(e: &Expr) -> Option<Expr> {
    if is_coordsys(e) {
        sys_parent(e).cloned()
    } else if is_point(e) {
        e.args().get(2).cloned()
    } else {
        None
    }
}

/// `_root`: the system or point at the top of the tree of parents.
pub fn root_of(e: &Expr) -> Expr {
    let mut e = e.clone();
    while let Some(p) = parent_of(&e) {
        e = p;
    }
    e
}

/// The name a system or point prints with.
fn printed(e: &Expr) -> String {
    if is_coordsys(e) {
        sys_name(e).to_string()
    } else {
        e.to_string()
    }
}

/// `_path(from_object, to_object)`: the index of the common ancestor and
/// the path from one to the other through it.
pub(crate) fn path(from: &Expr, to: &Expr) -> Result<(usize, Vec<Expr>)> {
    if root_of(from) != root_of(to) {
        return Err(value_error(format!(
            "No connecting path found between {} and {}",
            printed(from),
            printed(to)
        )));
    }
    let mut other_path = Vec::new();
    let mut obj = to.clone();
    while let Some(p) = parent_of(&obj) {
        other_path.push(obj);
        obj = p;
    }
    other_path.push(obj);
    let mut from_path = Vec::new();
    let mut obj = from.clone();
    while !other_path.contains(&obj) {
        from_path.push(obj.clone());
        obj = parent_of(&obj).expect("a common root");
    }
    let index = from_path.len();
    let at = other_path.iter().position(|o| *o == obj).expect("found");
    from_path.extend(other_path[..=at].iter().rev().cloned());
    Ok((index, from_path))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CoordsysRelationsContext {
    /// `sys.rotation_matrix(other)`: the direction cosine matrix of `sys`
    /// relative to `other`, and whether SymPy gives it as a mutable
    /// matrix (the identity, `eye(3)`).
    fn rotation_matrix(&self, sys: &Expr, other: &Expr) -> Result<(Matrix, bool)>;
    /// `sys.position_wrt(other)`: the position of the origin of `sys`
    /// relative to a point or system.
    fn sys_position_wrt(&self, sys: &Expr, other: &Expr) -> Result<Expr>;
    /// `sys.scalar_map(other)`: the base scalars of `sys` in terms of
    /// those of `other`.
    fn scalar_map(&self, sys: &Expr, other: &Expr) -> Result<Vec<(Expr, Expr)>>;
    /// `sys.locate_new(name, position, vector_names, variable_names)`.
    fn locate_new(
        &self,
        sys: &Expr,
        name: &str,
        position: &Expr,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> Result<Expr>;
    /// `sys.orient_new(name, orienters, location, vector_names,
    /// variable_names)`: one orienter (its matrix trigsimp'd) or a sequence
    /// of them.
    #[allow(clippy::too_many_arguments)]
    fn orient_new(
        &self,
        sys: &Expr,
        name: &str,
        orienters: &[Expr],
        single: bool,
        location: Option<Expr>,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> Result<Expr>;
}

impl CoordsysRelationsContext for crate::Context {
    fn rotation_matrix(&self, sys: &Expr, other: &Expr) -> Result<(Matrix, bool)> {
        if !is_coordsys(other) {
            return Err(type_error(format!(
                "{} is not a CoordSys3D",
                printed(other)
            )));
        }
        if other == sys {
            return Ok((Matrix::eye(self, 3), true));
        }
        if sys_parent(sys) == Some(other) {
            return Ok((self.parent_rotation(sys), false));
        }
        if sys_parent(other) == Some(sys) {
            return Ok((self.parent_rotation(other).transpose(), false));
        }
        let (rootindex, path) = path(sys, other)?;
        let mut result = Matrix::eye(self, 3);
        for p in &path[..rootindex] {
            result = self.matrix_multiply(&result, &self.parent_rotation(p), None);
        }
        for p in &path[rootindex + 1..] {
            result = self.matrix_multiply(&result, &self.parent_rotation(p).transpose(), None);
        }
        Ok((result, false))
    }
    fn sys_position_wrt(&self, sys: &Expr, other: &Expr) -> Result<Expr> {
        self.point_position_wrt(&self.sys_origin(sys), other)
    }
    fn scalar_map(&self, sys: &Expr, other: &Expr) -> Result<Vec<(Expr, Expr)>> {
        let origin = self.to_matrix(&self.sys_position_wrt(sys, other)?, other)?;
        let relocated: Vec<Expr> = self
            .base_scalars(other)
            .iter()
            .zip(&origin.data)
            .map(|(x, o)| self.sub_(x, o))
            .collect();
        let (rot, _) = self.rotation_matrix(sys, other)?;
        let vars = self.matrix_multiply(&rot, &Matrix::new(3, 1, relocated), None);
        let mut out = Vec::with_capacity(3);
        for (x, v) in self.base_scalars(sys).into_iter().zip(&vars.data) {
            out.push((x, self.trigsimp(v, "matching", false)?));
        }
        Ok(out)
    }
    fn locate_new(
        &self,
        sys: &Expr,
        name: &str,
        position: &Expr,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> Result<Expr> {
        let (v, s) = Self::names_from(sys, vectors, variables);
        self.coordsys_new(CoordSysSpec {
            name: name.into(),
            parent: Some(sys.clone()),
            location: Some(position.clone()),
            vector_names: Some(v),
            variable_names: Some(s),
            ..Default::default()
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn orient_new(
        &self,
        sys: &Expr,
        name: &str,
        orienters: &[Expr],
        single: bool,
        location: Option<Expr>,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> Result<Expr> {
        let (v, s) = Self::names_from(sys, vectors, variables);
        let matrix = if single {
            let m = self.orienter_matrix(&orienters[0], Some(sys))?;
            let data = m
                .data
                .iter()
                .map(|e| self.trigsimp(e, "matching", false))
                .collect::<Result<Vec<_>>>()?;
            Matrix::new(3, 3, data)
        } else {
            let mut m = Matrix::eye(self, 3);
            for o in orienters {
                m = self.matrix_multiply(&m, &self.orienter_matrix(o, Some(sys))?, None);
            }
            m
        };
        self.coordsys_new(CoordSysSpec {
            name: name.into(),
            parent: Some(sys.clone()),
            location,
            rotation: Some(matrix),
            vector_names: Some(v),
            variable_names: Some(s),
            ..Default::default()
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CoordsysRelationsContextInternal {
    /// The names a new system made from `sys` takes by default.
    fn names_from(
        sys: &Expr,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> ([String; 3], [String; 3]);
}

impl CoordsysRelationsContextInternal for crate::Context {
    fn names_from(
        sys: &Expr,
        vectors: Option<[String; 3]>,
        variables: Option<[String; 3]>,
    ) -> ([String; 3], [String; 3]) {
        let (v, s) = sys_names(sys);
        (
            vectors.unwrap_or(v.map(String::from)),
            variables.unwrap_or(s.map(String::from)),
        )
    }
}

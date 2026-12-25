//! `Point(Str(name), position[, parent])`: a point located at a vector
//! from a parent point (the origin of a system is one).
#[allow(unused_imports)]
use crate::prelude::*;

use super::coordsys::relations::path;
use super::{is_coordsys, is_point, is_vector, type_error};
use crate::error::Result;
use crate::expr::{Compound, Expr};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointContext {
    /// `Point(name, position, parent_point)`. The Python boundary checks
    /// the types of the arguments.
    fn point_new(&self, name: &str, position: &Expr, parent: Option<&Expr>) -> Result<Expr>;
    /// `p.position_wrt(other)`: the position of `p` relative to a point or
    /// a system (its origin).
    fn point_position_wrt(&self, p: &Expr, other: &Expr) -> Result<Expr>;
    /// `p.express_coordinates(system)`: the coordinates of `p` in a
    /// system.
    fn express_coordinates(&self, p: &Expr, system: &Expr) -> Result<Vec<Expr>>;
}

impl PointContext for crate::Context {
    fn point_new(&self, name: &str, position: &Expr, parent: Option<&Expr>) -> Result<Expr> {
        if !is_vector(position) {
            return Err(type_error("position should be an instance of Vector"));
        }
        let mut args = vec![self.str_atom(name), position.clone()];
        if let Some(p) = parent {
            if !is_point(p) {
                return Err(type_error("parent_point should be an instance of Point"));
            }
            args.push(p.clone());
        }
        Ok(self.vnode(Compound::Point, args))
    }
    fn point_position_wrt(&self, p: &Expr, other: &Expr) -> Result<Expr> {
        let other = if is_coordsys(other) {
            self.sys_origin(other)
        } else if is_point(other) {
            other.clone()
        } else {
            return Err(type_error(format!("{other}is not a Point or CoordSys3D")));
        };
        let pos = |q: &Expr| q.args()[1].clone();
        let parent = |q: &Expr| q.args().get(2).cloned();
        if other == *p {
            return Ok(self.vector_zero());
        }
        if parent(p).as_ref() == Some(&other) {
            return Ok(pos(p));
        }
        if parent(&other).as_ref() == Some(p) {
            return self.vec_py_mul(&self.int(-1), &pos(&other));
        }
        let (rootindex, path) = path(p, &other)?;
        let mut result = self.vector_zero();
        for q in &path[..rootindex] {
            result = self.vec_py_add(&result, &pos(q))?;
        }
        for q in &path[rootindex + 1..] {
            result = self.vec_py_sub(&result, &pos(q))?;
        }
        Ok(result)
    }
    fn express_coordinates(&self, p: &Expr, system: &Expr) -> Result<Vec<Expr>> {
        if !is_coordsys(system) {
            return Err(type_error("system should be an instance of CoordSys3D"));
        }
        let origin = self.sys_origin(system);
        let v = self.point_position_wrt(p, &origin)?;
        Ok(self.to_matrix(&v, system)?.data)
    }
}

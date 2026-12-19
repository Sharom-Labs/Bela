//! Geometric entities as SymPy sets (`GeometrySet`): membership and the
//! `union_sets` and `intersection_sets` handlers of
//! `sympy/geometry/entity.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{GArg, is_point};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

fn finite_elements(s: &Expr) -> Option<&[Expr]> {
    match s.node() {
        Node::Compound(Compound::FiniteSet, a) => Some(a),
        Node::Compound(Compound::EmptySet, _) => Some(&[]),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SetsContext {
    /// `GeometrySet._contains(other)`: a `FiniteSet` is contained when all
    /// its elements are.
    fn geom_set_contains(&self, s: &Expr, other: &Expr) -> Result<bool>;
}

impl SetsContext for crate::Context {
    fn geom_set_contains(&self, s: &Expr, other: &Expr) -> Result<bool> {
        if let Some(items) = finite_elements(other) {
            for i in items {
                if self.entity_contains(s, &GArg::Expr(i.clone()))? != Some(true) {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        Ok(self.entity_contains(s, &GArg::Expr(other.clone()))? == Some(true))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SetsContextInternal {
    /// `union_sets(GeometrySet, Set)`: the union as sets to replace the
    /// two, or `None`.
    fn geom_union_sets(&self, s: &Expr, o: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `intersection_sets(GeometrySet, Set)`: the points in a `FiniteSet`,
    /// with the other entities, or `None`.
    fn geom_intersection_sets(&self, s: &Expr, o: &Expr) -> Result<Option<Expr>>;
    /// `Union(*(non_points + [FiniteSet(*points)]))`.
    fn points_to_set(&self, inter: Vec<Expr>) -> Result<Expr>;
}

impl SetsContextInternal for crate::Context {
    fn geom_union_sets(&self, s: &Expr, o: &Expr) -> Result<Option<Vec<Expr>>> {
        if let Some(items) = finite_elements(o) {
            let mut other_points = vec![];
            for p in items {
                if !self.geom_set_contains(s, p)? {
                    other_points.push(p.clone());
                }
            }
            if other_points.len() == items.len() {
                return Ok(None);
            }
            let fs = self.finite_set(other_points, true)?;
            return self
                .set_union(vec![s.clone(), fs], true)
                .map(|u| Some(vec![u]));
        }
        if self.geom_set_contains(s, o)? {
            return Ok(Some(vec![s.clone()]));
        }
        Ok(None)
    }
    fn geom_intersection_sets(&self, s: &Expr, o: &Expr) -> Result<Option<Expr>> {
        let inter = if let Some(items) = finite_elements(o) {
            let mut keep = vec![];
            for p in items {
                let c = match self.geom_set_contains(s, p) {
                    Ok(b) => b,
                    Err(Error::NotImplemented(_)) => return Ok(None),
                    Err(e) => return Err(e),
                };
                if c {
                    keep.push(p.clone());
                }
            }
            keep
        } else {
            match self.entity_intersection(s, &GArg::Expr(o.clone())) {
                Ok(v) => v,
                Err(Error::NotImplemented(_)) => return Ok(None),
                Err(e) => return Err(e),
            }
        };
        self.points_to_set(inter).map(Some)
    }
    fn points_to_set(&self, inter: Vec<Expr>) -> Result<Expr> {
        let (points, mut non_points): (Vec<Expr>, Vec<Expr>) =
            inter.into_iter().partition(is_point);
        let fs = self.finite_set(points, true)?;
        non_points.push(fs);
        self.set_union(non_points, true)
    }
}

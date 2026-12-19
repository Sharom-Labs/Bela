//! The kinematics of the engine's own [`FrameGraph`]: Vectors are
//! [`Terms`] and measure numbers columns of entries, computed with the
//! engine's vector functions.
use super::frames::{FrameGraph, FrameId, PointId, set};
use super::kinematics::{self, Kinematics, Relation};
use super::point::{self, Points, Theory};
use super::{Term, Terms};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Node, Result};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

fn unsupported() -> Error {
    Error::Unsupported("vector operation not defined for these terms".into())
}

impl Kinematics for FrameGraph {
    type Frame = FrameId;
    type Vector = Terms<FrameId>;
    type Col = Vec<Expr>;
    type Err = Error;

    fn context(&self) -> Context {
        self.ctx.clone()
    }

    fn same(&self, a: &FrameId, b: &FrameId) -> bool {
        a == b
    }

    fn frame_name(&mut self, f: &FrameId) -> Result<String> {
        Ok(self.frames[f.0].name.clone())
    }

    fn adjacent(&mut self, f: &FrameId, rel: Relation) -> Result<Vec<FrameId>> {
        let fr = &self.frames[f.0];
        Ok(match rel {
            Relation::Orientation => fr.dcm.iter().map(|(g, _)| FrameId(*g)).collect(),
            Relation::AngVel => fr.ang_vel.iter().map(|(g, _)| FrameId(*g)).collect(),
            Relation::AngAcc => fr.ang_acc.iter().map(|(g, _)| FrameId(*g)).collect(),
        })
    }

    fn ang_edge(&mut self, a: &FrameId, b: &FrameId, acc: bool) -> Result<Option<Self::Vector>> {
        let fr = &self.frames[a.0];
        let list = if acc { &fr.ang_acc } else { &fr.ang_vel };
        Ok(list.iter().find(|(g, _)| *g == b.0).map(|(_, v)| v.clone()))
    }

    fn set_ang_edge(&mut self, a: &FrameId, b: &FrameId, v: Self::Vector, acc: bool) -> Result<()> {
        let fr = &mut self.frames[a.0];
        set(
            if acc {
                &mut fr.ang_acc
            } else {
                &mut fr.ang_vel
            },
            b.0,
            v,
        );
        Ok(())
    }

    fn orient_dcm(&mut self, child: &FrameId, parent: &FrameId, dcm: Expr) -> Result<()> {
        let m = bela_core::matrix_node::to_matrix(&dcm)?;
        self.set_dcm(*child, *parent, m.data);
        Ok(())
    }

    fn clear_variable_maps(&mut self, f: &FrameId) -> Result<()> {
        self.frames[f.0].var_maps.clear();
        Ok(())
    }

    fn variable_map(&mut self, a: &FrameId, b: &FrameId) -> Result<Vec<(Expr, Expr)>> {
        if let Some((_, m)) = self.frames[a.0].var_maps.iter().find(|(g, _)| *g == b.0) {
            return Ok(m.clone());
        }
        let dcm = FrameGraph::dcm(self, *a, *b)?;
        let vars = Matrix::new(3, 1, self.frames[b.0].varlist.clone());
        let mapped = self
            .ctx
            .matrix_multiply(&Matrix::new(3, 3, dcm), &vars, None);
        let map: Vec<(Expr, Expr)> = self.frames[a.0]
            .varlist
            .iter()
            .cloned()
            .zip(mapped.data)
            .collect();
        set(&mut self.frames[a.0].var_maps, b.0, map.clone());
        Ok(map)
    }

    fn time(&mut self) -> Result<Expr> {
        Ok(self.time.clone())
    }

    fn coordinate_frames(
        &mut self,
        col: Option<&Vec<Expr>>,
        scalar: Option<&Expr>,
        frame: &FrameId,
    ) -> Result<Vec<FrameId>> {
        let roots: Vec<Expr> = match (col, scalar) {
            (Some(c), _) => c.clone(),
            (None, Some(s)) => vec![s.clone()],
            _ => vec![],
        };
        let mut out: Vec<FrameId> = Vec::new();
        for e in crate::traverse::post_order(&roots) {
            if !matches!(e.node(), Node::Symbol(_)) {
                continue;
            }
            for (i, f) in self.frames.iter().enumerate() {
                if i != frame.0 && f.varlist.contains(&e) && !out.contains(&FrameId(i)) {
                    out.push(FrameId(i));
                }
            }
        }
        Ok(out)
    }

    fn index_error(&mut self, msg: &str) -> Error {
        Error::Index(msg.into())
    }

    fn v_zero(&mut self) -> Result<Self::Vector> {
        Ok(Vec::new())
    }

    fn v_axis(&mut self, f: &FrameId, i: usize) -> Result<Self::Vector> {
        let col = (0..3)
            .map(|j| self.ctx.integer(i64::from(i == j)))
            .collect();
        Ok(vec![Term { col, frame: *f }])
    }

    fn v_terms(&mut self, v: &Self::Vector) -> Result<Vec<(Vec<Expr>, FrameId)>> {
        Ok(v.iter().map(|t| (t.col.clone(), t.frame)).collect())
    }

    fn v_new(&mut self, terms: Vec<(Vec<Expr>, FrameId)>) -> Result<Self::Vector> {
        let c = self.ctx.clone();
        let terms = terms
            .into_iter()
            .map(|(col, frame)| Term { col, frame })
            .collect();
        c.pv_build_terms(self, terms)
    }

    fn v_add(&mut self, a: &Self::Vector, b: &Self::Vector) -> Result<Self::Vector> {
        if b.is_empty() {
            return Ok(a.clone());
        }
        let c = self.ctx.clone();
        c.pv_build_terms(self, a.iter().chain(b).cloned().collect())
    }

    fn v_neg(&mut self, v: &Self::Vector) -> Result<Self::Vector> {
        let m = self.ctx.integer(-1);
        self.v_scale(v, &m)
    }

    fn v_scale(&mut self, v: &Self::Vector, s: &Expr) -> Result<Self::Vector> {
        let c = self.ctx.clone();
        c.pv_scale(self, v, s)?.ok_or_else(unsupported)
    }

    fn v_cross(&mut self, a: &Self::Vector, b: &Self::Vector) -> Result<Self::Vector> {
        let c = self.ctx.clone();
        c.pv_cross(self, a, b)?.ok_or_else(unsupported)
    }

    fn v_express(&mut self, v: &Self::Vector, f: &FrameId) -> Result<Self::Vector> {
        let c = self.ctx.clone();
        c.pv_express(self, v, f)?.ok_or_else(unsupported)
    }

    fn v_normalize(&mut self, v: &Self::Vector) -> Result<Self::Vector> {
        let c = self.ctx.clone();
        let m = c.sqrt(&c.pv_dot(self, v, v)?)?;
        let inv = c.py_div(&c.one(), &m)?;
        self.v_scale(v, &inv)
    }

    fn v_is_zero(&mut self, v: &Self::Vector) -> Result<bool> {
        Ok(v.is_empty())
    }

    fn c_new(&mut self, entries: Vec<Expr>) -> Result<Vec<Expr>> {
        Ok(entries)
    }

    fn c_entries(&mut self, col: &Vec<Expr>) -> Result<Vec<Expr>> {
        Ok(col.clone())
    }

    fn c_diff(&mut self, col: &Vec<Expr>, var: &Expr) -> Result<Vec<Expr>> {
        col.iter().map(|e| self.ctx.diff1(e, var)).collect()
    }

    fn c_subs(&mut self, col: &Vec<Expr>, map: &[(Expr, Expr)]) -> Result<Vec<Expr>> {
        col.iter().map(|e| self.ctx.subs_dict(e, map)).collect()
    }

    fn dcm_constant(&mut self, a: &FrameId, b: &FrameId, var: &Expr) -> Result<bool> {
        let m = FrameGraph::dcm(self, *a, *b)?;
        for e in &m {
            if !self.ctx.diff1(e, var)?.is_zero() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn s_diff(&mut self, e: &Expr, var: &Expr, order: &Expr) -> Result<Expr> {
        self.ctx
            .derivative(e, &[(var.clone(), order.clone())], true)
    }

    fn s_subs(&mut self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr> {
        self.ctx.subs_dict(e, map)
    }

    fn s_arith(&self, op: super::Arith, a: &Expr, b: &Expr) -> Result<Expr> {
        self.ctx.py_arith(op, a, b)
    }

    fn s_is_zero(&mut self, e: &Expr) -> Result<bool> {
        let zero = self.ctx.zero();
        Ok(*e == zero || bela_polytools::pure_eq(e, &zero))
    }

    fn dcm_entries(&mut self, a: &FrameId, b: &FrameId) -> Result<(usize, usize, Vec<Expr>)> {
        Ok((3, 3, FrameGraph::dcm(self, *a, *b)?))
    }

    fn s_expand(&mut self, e: &Expr) -> Result<Expr> {
        self.ctx.expand(e)
    }

    fn s_trigsimp(&mut self, e: &Expr) -> Result<Expr> {
        self.ctx.trigsimp(e, "matching", false)
    }

    fn linear_coeffs(&mut self, col: &Vec<Expr>, speeds: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        let dicts = self.ctx.linear_eq_to_dict(col, speeds)?;
        Ok(dicts
            .into_iter()
            .map(|(_, d)| {
                speeds
                    .iter()
                    .map(|s| {
                        d.iter()
                            .find(|(k, _)| k == s)
                            .map_or_else(|| self.ctx.zero(), |(_, v)| v.clone())
                    })
                    .collect()
            })
            .collect())
    }
}

impl Points for FrameGraph {
    type Point = PointId;

    fn same_point(&self, a: &PointId, b: &PointId) -> bool {
        a == b
    }

    fn point_name(&mut self, p: &PointId) -> Result<String> {
        Ok(self.points[p.0].name.clone())
    }

    fn positions(&mut self, p: &PointId) -> Result<Vec<(PointId, Self::Vector)>> {
        Ok(self.points[p.0]
            .pos
            .iter()
            .map(|(q, v)| (PointId(*q), v.clone()))
            .collect())
    }

    fn set_position(&mut self, a: &PointId, b: &PointId, v: Self::Vector) -> Result<()> {
        set(&mut self.points[a.0].pos, b.0, v);
        Ok(())
    }

    fn motion(&mut self, p: &PointId, f: &FrameId, acc: bool) -> Result<Option<Self::Vector>> {
        let pt = &self.points[p.0];
        let list = if acc { &pt.acc } else { &pt.vel };
        Ok(list.iter().find(|(g, _)| *g == f.0).map(|(_, v)| v.clone()))
    }

    fn set_motion(&mut self, p: &PointId, f: &FrameId, v: Self::Vector, acc: bool) -> Result<()> {
        let pt = &mut self.points[p.0];
        set(if acc { &mut pt.acc } else { &mut pt.vel }, f.0, v);
        Ok(())
    }

    fn warn(&mut self, msg: &str) -> Result<()> {
        self.warnings.push(crate::error_text::filldedent(msg));
        Ok(())
    }

    fn is_value_error(&mut self, e: &Error) -> bool {
        matches!(e, Error::InvalidArgument(_))
    }

    fn no_path(&mut self, a: &PointId, b: &PointId) -> Error {
        Error::InvalidArgument(format!(
            "No Connecting Path found between {} and {}",
            self.points[b.0].name, self.points[a.0].name
        ))
    }
}

/// The kinematics of the graph as methods, for callers without a
/// [`Kinematics`] implementation of their own.
impl FrameGraph {
    /// `child.orient_axis(parent, axis, angle)`.
    pub fn orient_axis(
        &mut self,
        child: FrameId,
        parent: FrameId,
        axis: &Terms<FrameId>,
        angle: &Expr,
    ) -> Result<()> {
        kinematics::orient_axis(self, &child, &parent, axis, angle)
    }

    /// `child.orient_body_fixed(parent, angles, order)` (or, with
    /// `space`, `orient_space_fixed`); `order` like `"123"` or `"XYZ"`.
    pub fn orient_consecutive(
        &mut self,
        child: FrameId,
        parent: FrameId,
        angles: &[Expr],
        order: &str,
        space: bool,
    ) -> Result<()> {
        let axes = super::orient::rotation_order(order)
            .filter(|a| a.len() == 3 && angles.len() == 3)
            .ok_or_else(|| Error::Type("Body orientation takes 3 values & 3 orders".into()))?;
        kinematics::orient_consecutive(self, &child, &parent, angles, &axes, space)
    }

    /// `child.orient_quaternion(parent, q)`.
    pub fn orient_quaternion(&mut self, child: FrameId, parent: FrameId, q: &[Expr]) -> Result<()> {
        if q.len() != 4 {
            return Err(Error::Type(
                "Amounts are a list or tuple of length 4".into(),
            ));
        }
        kinematics::orient_quaternion(self, &child, &parent, q)
    }

    /// `child.orient_dcm(parent, dcm)` for a constant `dcm` (row-major
    /// `child.dcm(parent)`; no angular velocity is implied).
    pub fn orient_dcm_constant(&mut self, child: FrameId, parent: FrameId, dcm: Vec<Expr>) {
        let parent_orient = (0..9).map(|k| dcm[(k % 3) * 3 + k / 3].clone()).collect();
        self.set_dcm(child, parent, parent_orient);
    }

    /// `a.set_ang_vel(b, w)`.
    pub fn set_ang_vel(&mut self, a: FrameId, b: FrameId, w: Terms<FrameId>) -> Result<()> {
        kinematics::set_ang(self, &a, &b, w, false)
    }

    /// `a.set_ang_acc(b, alpha)`.
    pub fn set_ang_acc(&mut self, a: FrameId, b: FrameId, alpha: Terms<FrameId>) -> Result<()> {
        kinematics::set_ang(self, &a, &b, alpha, true)
    }

    /// `a.ang_vel_in(b)`.
    pub fn ang_vel_in(&mut self, a: FrameId, b: FrameId) -> Result<Terms<FrameId>> {
        kinematics::ang_vel_in(self, &a, &b)
    }

    /// `a.ang_acc_in(b)`.
    pub fn ang_acc_in(&mut self, a: FrameId, b: FrameId) -> Result<Terms<FrameId>> {
        kinematics::ang_acc_in(self, &a, &b)
    }

    /// `v.dt(frame)` (`time_derivative(v, frame, order)`).
    pub fn dt(&mut self, v: &Terms<FrameId>, frame: FrameId, order: u64) -> Result<Terms<FrameId>> {
        kinematics::dt(self, v, &frame, order)
    }

    /// `v.diff(var, frame)`.
    pub fn diff(
        &mut self,
        v: &Terms<FrameId>,
        var: &Expr,
        frame: FrameId,
    ) -> Result<Terms<FrameId>> {
        kinematics::diff(self, v, var, &frame, true)
    }

    /// `express(v, frame, variables)`.
    pub fn express(
        &mut self,
        v: &Terms<FrameId>,
        frame: FrameId,
        variables: bool,
    ) -> Result<Terms<FrameId>> {
        if variables {
            kinematics::express_vector_variables(self, v, &frame)
        } else {
            self.v_express(v, &frame)
        }
    }

    /// `partial_velocity([v], speeds, frame)[0]`: the partial velocities of
    /// `v` with respect to each of `speeds`.
    pub fn partial_velocity(
        &mut self,
        v: &Terms<FrameId>,
        speeds: &[Expr],
    ) -> Result<Vec<Terms<FrameId>>> {
        let mut r = kinematics::partial_velocities(self, std::slice::from_ref(v), speeds)?;
        Ok(r.pop().unwrap_or_default())
    }

    /// `p.set_pos(q, r)`.
    pub fn set_pos(&mut self, p: PointId, q: PointId, r: Terms<FrameId>) -> Result<()> {
        point::set_pos(self, &p, &q, r)
    }

    /// `p.pos_from(q)`.
    pub fn pos_from(&mut self, p: PointId, q: PointId) -> Result<Terms<FrameId>> {
        point::pos_from(self, &p, &q)
    }

    /// `p.set_vel(frame, v)`.
    pub fn set_vel(&mut self, p: PointId, frame: FrameId, v: Terms<FrameId>) -> Result<()> {
        self.set_motion(&p, &frame, v, false)
    }

    /// `p.set_acc(frame, a)`.
    pub fn set_acc(&mut self, p: PointId, frame: FrameId, a: Terms<FrameId>) -> Result<()> {
        self.set_motion(&p, &frame, a, true)
    }

    /// `p.vel(frame)`.
    pub fn vel(&mut self, p: PointId, frame: FrameId) -> Result<Terms<FrameId>> {
        point::vel(self, &p, &frame)
    }

    /// `p.acc(frame)`.
    pub fn acc(&mut self, p: PointId, frame: FrameId) -> Result<Terms<FrameId>> {
        point::acc(self, &p, &frame)
    }

    /// `p.v2pt_theory(q, out, frame)` and its siblings.
    pub fn theory(
        &mut self,
        p: PointId,
        q: PointId,
        out: FrameId,
        frame: FrameId,
        which: Theory,
    ) -> Result<Terms<FrameId>> {
        point::theory(self, &p, &q, &out, &frame, which)
    }
}

//! The engine's own frame and point registry: frames by id, their direction
//! cosine matrices with each other and the cache of composed ones, as
//! `ReferenceFrame`'s `_dcm_dict` and `_dcm_cache` hold them, their angular
//! velocities and accelerations, and points with their positions, velocities
//! and accelerations (the kinematics over them are in `graph.rs`).
use super::{Frames, Terms};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr};
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// A frame of a [`FrameGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameId(pub usize);

/// A point of a [`FrameGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PointId(pub usize);

pub(super) struct Frame {
    pub(super) name: String,
    /// `_dcm_dict`: `self.dcm(other)` for the frames oriented directly
    /// with this one, in insertion order.
    pub(super) dcm: Vec<(usize, Vec<Expr>)>,
    /// `_dcm_cache`.
    pub(super) cache: Vec<(usize, Vec<Expr>)>,
    /// `_ang_vel_dict` and `_ang_acc_dict`.
    pub(super) ang_vel: Vec<(usize, Terms<FrameId>)>,
    pub(super) ang_acc: Vec<(usize, Terms<FrameId>)>,
    /// `varlist`: the coordinate symbols `name_x`, `name_y`, `name_z`.
    pub(super) varlist: Vec<Expr>,
    /// `_var_dict`: `variable_map(other)` by `other`.
    pub(super) var_maps: Vec<(usize, Vec<(Expr, Expr)>)>,
}

pub(super) struct Point {
    pub(super) name: String,
    /// `_pos_dict` (by point), `_vel_dict` and `_acc_dict` (by frame).
    pub(super) pos: Vec<(usize, Terms<FrameId>)>,
    pub(super) vel: Vec<(usize, Terms<FrameId>)>,
    pub(super) acc: Vec<(usize, Terms<FrameId>)>,
}

/// Frames and points with their relative orientations and motions.
pub struct FrameGraph {
    pub(super) ctx: Context,
    pub(super) frames: Vec<Frame>,
    pub(super) points: Vec<Point>,
    /// `dynamicsymbols._t`.
    pub(super) time: Expr,
    /// The warnings SymPy would have issued, oldest first.
    pub warnings: Vec<String>,
}

fn transpose(m: &[Expr]) -> Vec<Expr> {
    (0..9).map(|k| m[(k % 3) * 3 + k / 3].clone()).collect()
}

pub(super) fn set<T>(list: &mut Vec<(usize, T)>, k: usize, v: T) {
    match list.iter_mut().find(|(f, _)| *f == k) {
        Some(slot) => slot.1 = v,
        None => list.push((k, v)),
    }
}

impl FrameGraph {
    /// An empty graph; time is the symbol `t`.
    pub fn new(ctx: &Context) -> Self {
        FrameGraph {
            ctx: ctx.clone(),
            frames: Vec::new(),
            points: Vec::new(),
            time: ctx.symbol("t"),
            warnings: Vec::new(),
        }
    }

    /// The context of the graph's expressions.
    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// The time symbol (`dynamicsymbols._t`).
    pub fn time(&self) -> &Expr {
        &self.time
    }

    /// `ReferenceFrame(name)`, with the coordinate symbols `name_x`,
    /// `name_y` and `name_z`.
    pub fn add_frame(&mut self, name: &str) -> FrameId {
        let varlist = ["x", "y", "z"]
            .iter()
            .map(|a| self.ctx.symbol(&format!("{name}_{a}")))
            .collect();
        self.frames.push(Frame {
            name: name.to_string(),
            dcm: Vec::new(),
            cache: Vec::new(),
            ang_vel: Vec::new(),
            ang_acc: Vec::new(),
            varlist,
            var_maps: Vec::new(),
        });
        FrameId(self.frames.len() - 1)
    }

    /// The number of frames.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn name(&self, f: FrameId) -> &str {
        &self.frames[f.0].name
    }

    /// The coordinate symbols of `f` (`f.varlist`).
    pub fn varlist(&self, f: FrameId) -> &[Expr] {
        &self.frames[f.0].varlist
    }

    /// `Point(name)`.
    pub fn add_point(&mut self, name: &str) -> PointId {
        self.points.push(Point {
            name: name.to_string(),
            pos: Vec::new(),
            vel: Vec::new(),
            acc: Vec::new(),
        });
        PointId(self.points.len() - 1)
    }

    /// The number of points.
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// `point.name`.
    pub fn point_name(&self, p: PointId) -> &str {
        &self.points[p.0].name
    }

    /// `child._dcm(parent, parent_orient)`: orient `child` relative to
    /// `parent` with `parent.dcm(child) == parent_orient` (row-major),
    /// replacing the relations of `child` when it was already related to
    /// `parent`.
    pub fn set_dcm(&mut self, child: FrameId, parent: FrameId, parent_orient: Vec<Expr>) {
        let (c, p) = (child.0, parent.0);
        if self.frames[c].cache.iter().any(|(f, _)| *f == p) {
            let related: Vec<usize> = self.frames[c].cache.iter().map(|(f, _)| *f).collect();
            for f in related {
                self.frames[f].dcm.retain(|(g, _)| *g != c);
                self.frames[f].cache.retain(|(g, _)| *g != c);
            }
            self.frames[c].dcm.clear();
            self.frames[c].cache.clear();
        }
        let t = transpose(&parent_orient);
        set(&mut self.frames[c].dcm, p, t.clone());
        set(&mut self.frames[p].dcm, c, parent_orient.clone());
        set(&mut self.frames[c].cache, p, t);
        set(&mut self.frames[p].cache, c, parent_orient);
    }

    /// The shortest chain of orientations from `a` to `b` (`_dict_list`).
    fn path(&self, a: usize, b: usize) -> crate::Result<Vec<usize>> {
        let mut paths = vec![vec![a]];
        let mut i = 0;
        while i < paths.len() {
            let current = paths[i].clone();
            i += 1;
            let last = *current.last().expect("nonempty path");
            if last == b {
                return Ok(current);
            }
            for (f, _) in &self.frames[last].dcm {
                if !current.contains(f) {
                    let mut p = current.clone();
                    p.push(*f);
                    paths.push(p);
                }
            }
        }
        Err(Error::InvalidArgument(format!(
            "No connecting orientation path found between {} and {}.",
            self.frames[a].name, self.frames[b].name
        )))
    }

    /// `a.dcm(b)` (row-major), composed along the shortest chain of
    /// orientations and cached both ways.
    pub fn dcm(&mut self, a: FrameId, b: FrameId) -> crate::Result<Vec<Expr>> {
        if let Some((_, m)) = self.frames[a.0].cache.iter().find(|(f, _)| *f == b.0) {
            return Ok(m.clone());
        }
        let path = self.path(a.0, b.0)?;
        let c = &self.ctx;
        let mut out = Matrix::new(
            3,
            3,
            (0..9).map(|k| c.integer(i64::from(k % 4 == 0))).collect(),
        );
        for w in path.windows(2) {
            let step = &self.frames[w[0]]
                .dcm
                .iter()
                .find(|(f, _)| *f == w[1])
                .expect("edge")
                .1;
            out = c.matrix_multiply(&out, &Matrix::new(3, 3, step.clone()), None);
        }
        let t = transpose(&out.data);
        set(&mut self.frames[a.0].cache, b.0, out.data.clone());
        set(&mut self.frames[b.0].cache, a.0, t);
        Ok(out.data)
    }
}

impl Frames for FrameGraph {
    type Frame = FrameId;
    type Err = Error;

    fn same(&self, a: &FrameId, b: &FrameId) -> bool {
        a == b
    }

    fn dcm(&mut self, a: &FrameId, b: &FrameId) -> crate::Result<(Vec<Expr>, bool)> {
        Ok((FrameGraph::dcm(self, *a, *b)?, a != b))
    }

    fn is_zero(&mut self, e: &Expr) -> crate::Result<bool> {
        let zero = self.ctx.zero();
        Ok(*e == zero || bela_polytools::pure_eq(e, &zero))
    }
}

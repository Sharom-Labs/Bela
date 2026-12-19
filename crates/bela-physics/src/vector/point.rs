//! Point kinematics (`sympy.physics.vector.Point`): relative positions,
//! the automatic velocity search, accelerations and the one- and
//! two-point theorems, in the order of SymPy's methods.
pub mod state;

use super::kinematics::{self, Kinematics};
use crate::Error;
#[allow(unused_imports)]
use crate::prelude::*;

/// One of a point's relations, SymPy's `_pdlist[num]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointRelation {
    /// `_pos_dict`: points.
    Position = 0,
    /// `_vel_dict`: frames.
    Velocity = 1,
    /// `_acc_dict`: frames.
    Acceleration = 2,
}

/// A point's positions from other points (`_pos_dict.items()`).
pub type Positions<P> = Vec<(<P as Points>::Point, <P as Kinematics>::Vector)>;

/// A point graph over a frame graph.
pub trait Points: Kinematics {
    /// A point (cheap to clone).
    type Point: Clone;

    /// Whether `a` and `b` are the same point.
    fn same_point(&self, a: &Self::Point, b: &Self::Point) -> bool;
    /// `point.name`.
    fn point_name(&mut self, p: &Self::Point) -> Result<String, Self::Err>;
    /// `p._pos_dict.items()`, in insertion order.
    fn positions(&mut self, p: &Self::Point) -> Result<Positions<Self>, Self::Err>;
    /// `a._pos_dict[b] = v`.
    fn set_position(
        &mut self,
        a: &Self::Point,
        b: &Self::Point,
        v: Self::Vector,
    ) -> Result<(), Self::Err>;
    /// `p._vel_dict.get(f)` (or `_acc_dict`).
    fn motion(
        &mut self,
        p: &Self::Point,
        f: &Self::Frame,
        acc: bool,
    ) -> Result<Option<Self::Vector>, Self::Err>;
    /// `p._vel_dict[f] = v` (or `_acc_dict`).
    fn set_motion(
        &mut self,
        p: &Self::Point,
        f: &Self::Frame,
        v: Self::Vector,
        acc: bool,
    ) -> Result<(), Self::Err>;
    /// `warnings.warn(filldedent(msg))`.
    fn warn(&mut self, msg: &str) -> Result<(), Self::Err>;
    /// Whether `e` is a `ValueError`.
    fn is_value_error(&mut self, e: &Self::Err) -> bool;
    /// SymPy's error for no chain of positions from `a` to `b`:
    /// `ValueError('No Connecting Path found between ' + b.name + ' and '
    /// + a.name)`.
    fn no_path(&mut self, a: &Self::Point, b: &Self::Point) -> Self::Err;
}

/// `a.set_pos(b, v)`: `v` from `b` to `a` and `-v` back.
pub fn set_pos<P: Points>(
    p: &mut P,
    a: &P::Point,
    b: &P::Point,
    v: P::Vector,
) -> Result<(), P::Err> {
    let n = p.v_neg(&v)?;
    p.set_position(a, b, v)?;
    p.set_position(b, a, n)
}

/// `a.locatenew`'s relation: `new` at `v` from `a`.
pub fn locate<P: Points>(
    p: &mut P,
    a: &P::Point,
    new: &P::Point,
    v: P::Vector,
) -> Result<(), P::Err> {
    let n = p.v_neg(&v)?;
    set_pos(p, new, a, v)?;
    set_pos(p, a, new, n)
}

/// `a._pdict_list(b, 0)`: SymPy's search for the shortest chain of
/// positions (every simple path from `a` grown until none is added).
pub fn point_path<P: Points>(
    p: &mut P,
    a: &P::Point,
    b: &P::Point,
) -> Result<Vec<P::Point>, P::Err> {
    let eq = |p: &P, x: &[P::Point], y: &[P::Point]| {
        x.len() == y.len() && x.iter().zip(y).all(|(u, v)| p.same_point(u, v))
    };
    let mut out: Vec<Vec<P::Point>> = vec![vec![a.clone()]];
    let mut old: Vec<Vec<P::Point>> = vec![vec![]];
    while !(out.len() == old.len() && out.iter().zip(&old).all(|(x, y)| eq(p, x, y))) {
        old = out.clone();
        let mut i = 0;
        while i < out.len() {
            let path = out[i].clone();
            i += 1;
            let last = path.last().expect("nonempty path").clone();
            for (next, _) in p.positions(&last)? {
                if !path.iter().any(|x| p.same_point(x, &next)) {
                    let mut candidate = path.clone();
                    candidate.push(next);
                    if !out.iter().any(|x| eq(p, x, &candidate)) {
                        out.push(candidate);
                    }
                }
            }
        }
    }
    for path in &old {
        if !p.same_point(path.last().expect("nonempty path"), b) {
            if let Some(i) = out.iter().position(|x| eq(p, x, path)) {
                out.remove(i);
            }
        }
    }
    out.sort_by_key(Vec::len);
    match out.into_iter().next() {
        Some(path) => Ok(path),
        None => Err(p.no_path(a, b)),
    }
}

/// `a.pos_from(b)`: the positions along the path summed.
pub fn pos_from<P: Points>(p: &mut P, a: &P::Point, b: &P::Point) -> Result<P::Vector, P::Err> {
    let mut out = p.v_zero()?;
    let path = point_path(p, a, b)?;
    for w in path.windows(2) {
        let edge = p
            .positions(&w[0])?
            .into_iter()
            .find(|(q, _)| p.same_point(q, &w[1]))
            .map(|(_, v)| v)
            .ok_or_else(|| Error::Key("position".into()))?;
        out = p.v_add(&out, &edge)?;
    }
    Ok(out)
}

/// `point.vel(frame)`: the stored velocity, or the first found breadth
/// first through the positions from a point whose velocity in `frame` is
/// known (stored), with SymPy's warnings.
pub fn vel<P: Points>(p: &mut P, point: &P::Point, frame: &P::Frame) -> Result<P::Vector, P::Err> {
    if let Some(v) = p.motion(point, frame, false)? {
        return Ok(v);
    }
    let mut found = false;
    let mut cyclic = false;
    let mut visited: Vec<P::Point> = Vec::new();
    let mut queue: std::collections::VecDeque<P::Point> = [point.clone()].into();
    let mut candidates: Vec<P::Point> = Vec::new();
    while let Some(node) = queue.pop_front() {
        if visited.iter().any(|x| p.same_point(x, &node)) {
            continue;
        }
        visited.push(node.clone());
        for (neighbor, position) in p.positions(&node)? {
            if visited.iter().any(|x| p.same_point(x, &neighbor)) {
                continue;
            }
            if let Err(e) = p.v_express(&position, frame) {
                if p.is_value_error(&e) {
                    continue;
                }
                return Err(e);
            }
            if queue.iter().any(|x| p.same_point(x, &neighbor)) {
                cyclic = true;
            }
            let Some(velocity) = p.motion(&neighbor, frame, false)? else {
                queue.push_back(neighbor);
                continue;
            };
            candidates.push(neighbor.clone());
            if !found {
                let r = pos_from(p, point, &neighbor)?;
                let d = kinematics::dt(p, &r, frame, 1)?;
                let v = p.v_add(&d, &velocity)?;
                p.set_motion(point, frame, v, false)?;
                found = true;
            }
        }
    }
    if cyclic {
        p.warn(
            "Kinematic loops are defined among the positions of points. This is likely not \
             desired and may cause errors in your calculations.",
        )?;
    }
    if candidates.len() > 1 {
        let others = candidates[1..]
            .iter()
            .map(|c| p.point_name(c))
            .collect::<Result<Vec<_>, _>>()?;
        let msg = format!(
            "Velocity of {} automatically calculated based on point {} but it is also possible \
             from points(s): [{}]. Velocities from these points are not necessarily the same. \
             This may cause errors in your calculations.",
            p.point_name(point)?,
            p.point_name(&candidates[0])?,
            others.join(", ")
        );
        p.warn(&msg)?;
    }
    if !found {
        let msg = format!(
            "Velocity of point {} has not been defined in ReferenceFrame {}.",
            p.point_name(point)?,
            p.frame_name(frame)?
        );
        return Err(Error::InvalidArgument(crate::error_text::filldedent(&msg)).into());
    }
    Ok(p.motion(point, frame, false)?.expect("velocity just set"))
}

/// `point.acc(frame)`: the stored acceleration, else the time derivative
/// of the velocity (zero when the velocity is).
pub fn acc<P: Points>(p: &mut P, point: &P::Point, frame: &P::Frame) -> Result<P::Vector, P::Err> {
    if let Some(a) = p.motion(point, frame, true)? {
        return Ok(a);
    }
    let v = vel(p, point, frame)?;
    if p.v_is_zero(&v)? {
        return p.v_zero();
    }
    let stored = p
        .motion(point, frame, false)?
        .ok_or_else(|| Error::Key("velocity".into()))?;
    kinematics::dt(p, &stored, frame, 1)
}

/// Which theorem [`theory`] applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theory {
    /// `v1pt_theory`: a point moving in a frame.
    V1,
    /// `v2pt_theory`: two points fixed in a frame.
    V2,
    /// `a1pt_theory`.
    A1,
    /// `a2pt_theory`.
    A2,
}

/// `point.v1pt_theory(other, out, frame)` and its siblings: the velocity
/// (or acceleration) of `point` in `out` from that of `other`, set and
/// returned.
pub fn theory<P: Points>(
    p: &mut P,
    point: &P::Point,
    other: &P::Point,
    out: &P::Frame,
    frame: &P::Frame,
    which: Theory,
) -> Result<P::Vector, P::Err> {
    let dist = pos_from(p, point, other)?;
    match which {
        Theory::V1 | Theory::V2 => {
            let local = match which {
                Theory::V1 => Some(vel(p, point, frame)?),
                _ => None,
            };
            let base = vel(p, other, out)?;
            let omega = kinematics::ang_vel_in(p, frame, out)?;
            let spin = p.v_cross(&omega, &dist)?;
            let v = match local {
                Some(local) => {
                    let s = p.v_add(&local, &base)?;
                    p.v_add(&s, &spin)?
                }
                None => p.v_add(&base, &spin)?,
            };
            p.set_motion(point, out, v, false)?;
            vel(p, point, out)
        }
        Theory::A1 | Theory::A2 => {
            let local_v = match which {
                Theory::A1 => Some(vel(p, point, frame)?),
                _ => None,
            };
            let base = acc(p, other, out)?;
            let local_a = match which {
                Theory::A1 => Some(acc(p, point, frame)?),
                _ => None,
            };
            let omega = kinematics::ang_vel_in(p, frame, out)?;
            let alpha = kinematics::ang_acc_in(p, frame, out)?;
            let mut a = match (local_a, local_v) {
                (Some(la), Some(lv)) => {
                    let coriolis = p.v_cross(&omega, &lv)?;
                    let two = p.context().integer(2);
                    let coriolis = p.v_scale(&coriolis, &two)?;
                    let s = p.v_add(&la, &coriolis)?;
                    p.v_add(&s, &base)?
                }
                _ => base,
            };
            let euler = p.v_cross(&alpha, &dist)?;
            a = p.v_add(&a, &euler)?;
            let inner = p.v_cross(&omega, &dist)?;
            let centripetal = p.v_cross(&omega, &inner)?;
            a = p.v_add(&a, &centripetal)?;
            p.set_motion(point, out, a, true)?;
            acc(p, point, out)
        }
    }
}

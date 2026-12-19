//! Frame kinematics: relation paths, angular velocity and acceleration,
//! time derivatives (`time_derivative`, `Vector.dt`), `Vector.diff`,
//! `express(..., variables=True)` and the orientation methods, each in the
//! order of SymPy's code.
//!
//! The algorithms run over a [`Kinematics`] implementation, which keeps
//! the graph's state (SymPy's per-frame dictionaries) and does the Vector
//! and measure-number arithmetic. The Python bindings implement it over
//! `ReferenceFrame` and `Vector` objects (so their public dictionaries
//! fill as SymPy's do); [`super::FrameGraph`] is the engine's own.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr};
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// One of a frame's relations, SymPy's `_dlist[num]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// `_dcm_dict`.
    Orientation = 0,
    /// `_ang_vel_dict`.
    AngVel = 1,
    /// `_ang_acc_dict`.
    AngAcc = 2,
}

impl Relation {
    fn label(self) -> &'static str {
        match self {
            Relation::Orientation => "orientation",
            Relation::AngVel => "angular velocity",
            Relation::AngAcc => "angular acceleration",
        }
    }
}

/// A Vector's terms, `(measure numbers, frame)` pairs (`Vector.args`).
pub type VTerms<K> = Vec<(<K as Kinematics>::Col, <K as Kinematics>::Frame)>;

/// A frame graph with its Vector arithmetic.
pub trait Kinematics {
    /// A frame (cheap to clone).
    type Frame: Clone;
    /// A Vector.
    type Vector: Clone;
    /// A measure-number column (`Vector.args[i][0]`).
    type Col: Clone;
    /// The caller's error, which carries the engine's.
    type Err: From<Error>;

    /// The context expressions are built in.
    fn context(&self) -> crate::Context;
    /// Whether `a` and `b` are the same frame.
    fn same(&self, a: &Self::Frame, b: &Self::Frame) -> bool;
    /// `frame.name`.
    fn frame_name(&mut self, f: &Self::Frame) -> Result<String, Self::Err>;
    /// The frames `f` has the relation `rel` with, in insertion order.
    fn adjacent(&mut self, f: &Self::Frame, rel: Relation) -> Result<Vec<Self::Frame>, Self::Err>;
    /// `a._ang_vel_dict[b]` (or `_ang_acc_dict`), when present.
    fn ang_edge(
        &mut self,
        a: &Self::Frame,
        b: &Self::Frame,
        acc: bool,
    ) -> Result<Option<Self::Vector>, Self::Err>;
    /// `a._ang_vel_dict[b] = v` (or `_ang_acc_dict`).
    fn set_ang_edge(
        &mut self,
        a: &Self::Frame,
        b: &Self::Frame,
        v: Self::Vector,
        acc: bool,
    ) -> Result<(), Self::Err>;
    /// `child._dcm(parent, dcm)`, `dcm` an `ImmutableDenseMatrix`.
    fn orient_dcm(
        &mut self,
        child: &Self::Frame,
        parent: &Self::Frame,
        dcm: Expr,
    ) -> Result<(), Self::Err>;
    /// `f._var_dict = {}`.
    fn clear_variable_maps(&mut self, f: &Self::Frame) -> Result<(), Self::Err>;
    /// `a.variable_map(b)`: the coordinate symbols of `a` in terms of
    /// those of `b`.
    fn variable_map(
        &mut self,
        a: &Self::Frame,
        b: &Self::Frame,
    ) -> Result<Vec<(Expr, Expr)>, Self::Err>;
    /// `dynamicsymbols._t`.
    fn time(&mut self) -> Result<Expr, Self::Err>;
    /// The frames other than `frame` whose coordinate symbols are free in
    /// `col` (or, without `col`, in `scalar`), each once.
    fn coordinate_frames(
        &mut self,
        col: Option<&Self::Col>,
        scalar: Option<&Expr>,
        frame: &Self::Frame,
    ) -> Result<Vec<Self::Frame>, Self::Err>;
    /// An error of SymPy's: `IndexError(msg)`.
    fn index_error(&mut self, msg: &str) -> Self::Err;

    /// `Vector(0)`.
    fn v_zero(&mut self) -> Result<Self::Vector, Self::Err>;
    /// `frame.x`, `frame.y` or `frame.z`.
    fn v_axis(&mut self, f: &Self::Frame, i: usize) -> Result<Self::Vector, Self::Err>;
    /// `v.args`.
    fn v_terms(&mut self, v: &Self::Vector) -> Result<VTerms<Self>, Self::Err>;
    /// `Vector(terms)`.
    fn v_new(&mut self, terms: VTerms<Self>) -> Result<Self::Vector, Self::Err>;
    /// `a + b`.
    fn v_add(&mut self, a: &Self::Vector, b: &Self::Vector) -> Result<Self::Vector, Self::Err>;
    /// `-v`.
    fn v_neg(&mut self, v: &Self::Vector) -> Result<Self::Vector, Self::Err>;
    /// `s * v`.
    fn v_scale(&mut self, v: &Self::Vector, s: &Expr) -> Result<Self::Vector, Self::Err>;
    /// `a ^ b`.
    fn v_cross(&mut self, a: &Self::Vector, b: &Self::Vector) -> Result<Self::Vector, Self::Err>;
    /// `v.express(f)`.
    fn v_express(&mut self, v: &Self::Vector, f: &Self::Frame) -> Result<Self::Vector, Self::Err>;
    /// `v.normalize()`.
    fn v_normalize(&mut self, v: &Self::Vector) -> Result<Self::Vector, Self::Err>;
    /// `v == 0`.
    fn v_is_zero(&mut self, v: &Self::Vector) -> Result<bool, Self::Err>;

    /// `ImmutableMatrix(entries)`, a column.
    fn c_new(&mut self, entries: Vec<Expr>) -> Result<Self::Col, Self::Err>;
    /// The entries of a column.
    fn c_entries(&mut self, col: &Self::Col) -> Result<Vec<Expr>, Self::Err>;
    /// `col.diff(var)`.
    fn c_diff(&mut self, col: &Self::Col, var: &Expr) -> Result<Self::Col, Self::Err>;
    /// `col.subs(map)` (`map` a dict).
    fn c_subs(&mut self, col: &Self::Col, map: &[(Expr, Expr)]) -> Result<Self::Col, Self::Err>;
    /// `a.dcm(b).diff(var) == zeros(3, 3)`.
    fn dcm_constant(
        &mut self,
        a: &Self::Frame,
        b: &Self::Frame,
        var: &Expr,
    ) -> Result<bool, Self::Err>;
    /// `diff(e, var, order)`.
    fn s_diff(&mut self, e: &Expr, var: &Expr, order: &Expr) -> Result<Expr, Self::Err>;
    /// `e.subs(map)` (`map` a dict).
    fn s_subs(&mut self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr, Self::Err>;
    /// `a op b` with Python's operator.
    fn s_arith(&self, op: super::Arith, a: &Expr, b: &Expr) -> Result<Expr, Self::Err>;
    /// `e == 0`.
    fn s_is_zero(&mut self, e: &Expr) -> Result<bool, Self::Err>;
    /// `a.dcm(b)`: its shape and entries, row by row (an orientation set
    /// from a matrix of another shape keeps it).
    fn dcm_entries(
        &mut self,
        a: &Self::Frame,
        b: &Self::Frame,
    ) -> Result<(usize, usize, Vec<Expr>), Self::Err>;
    /// `expand(e)`.
    fn s_expand(&mut self, e: &Expr) -> Result<Expr, Self::Err>;
    /// `trigsimp(e, recursive=True)`.
    fn s_trigsimp(&mut self, e: &Expr) -> Result<Expr, Self::Err>;
    /// `linear_eq_to_matrix(col, speeds)[0]`: the coefficients of `speeds`
    /// in each entry of `col` (a row per entry).
    fn linear_coeffs(
        &mut self,
        col: &Self::Col,
        speeds: &[Expr],
    ) -> Result<Vec<Vec<Expr>>, Self::Err>;
}

/// `partial_velocity(vels, speeds, frame)`: for each Vector, its partial
/// velocities with respect to each speed (the coefficients of the speed
/// in each measure number, times the term frame's axes).
pub fn partial_velocities<K: Kinematics>(
    k: &mut K,
    vels: &[K::Vector],
    speeds: &[Expr],
) -> Result<Vec<Vec<K::Vector>>, K::Err> {
    let mut out = Vec::with_capacity(vels.len());
    for vel in vels {
        let mut partials = (0..speeds.len())
            .map(|_| k.v_zero())
            .collect::<Result<Vec<_>, _>>()?;
        for (col, f) in k.v_terms(vel)? {
            let mat = k.linear_coeffs(&col, speeds)?;
            for (i, p) in partials.iter_mut().enumerate() {
                for (dim, row) in mat.iter().enumerate().take(3) {
                    if !k.s_is_zero(&row[i])? {
                        let axis = k.v_axis(&f, dim)?;
                        let part = k.v_scale(&axis, &row[i])?;
                        *p = k.v_add(p, &part)?;
                    }
                }
            }
        }
        out.push(partials);
    }
    Ok(out)
}

/// The update of a dict by `map`'s pairs (later keys replace the values
/// of earlier equal ones in place).
fn update(dict: &mut Vec<(Expr, Expr)>, map: Vec<(Expr, Expr)>) {
    for (k, v) in map {
        match dict.iter_mut().find(|(o, _)| *o == k) {
            Some(slot) => slot.1 = v,
            None => dict.push((k, v)),
        }
    }
}

/// `frame._dict_list(other, num)`: the shortest chain of relations `rel`
/// from `a` to `b` (breadth first, in insertion order).
pub fn frame_path<K: Kinematics>(
    k: &mut K,
    a: &K::Frame,
    b: &K::Frame,
    rel: Relation,
) -> Result<Vec<K::Frame>, K::Err> {
    let mut paths = vec![vec![a.clone()]];
    let mut i = 0;
    while i < paths.len() {
        let current = paths[i].clone();
        i += 1;
        let last = current.last().expect("nonempty path").clone();
        if k.same(&last, b) {
            return Ok(current);
        }
        for f in k.adjacent(&last, rel)? {
            if !current.iter().any(|c| k.same(c, &f)) {
                let mut p = current.clone();
                p.push(f);
                paths.push(p);
            }
        }
    }
    Err(Error::InvalidArgument(format!(
        "No connecting {} path found between {} and {}.",
        rel.label(),
        k.frame_name(a)?,
        k.frame_name(b)?
    ))
    .into())
}

/// `a.ang_vel_in(b)`: the angular velocities along the path summed.
pub fn ang_vel_in<K: Kinematics>(
    k: &mut K,
    a: &K::Frame,
    b: &K::Frame,
) -> Result<K::Vector, K::Err> {
    let path = frame_path(k, a, b, Relation::AngVel)?;
    let mut out = k.v_zero()?;
    for w in path.windows(2) {
        let edge = k
            .ang_edge(&w[0], &w[1], false)?
            .ok_or_else(|| Error::Key("angular velocity".into()))?;
        out = k.v_add(&out, &edge)?;
    }
    Ok(out)
}

/// `a.ang_acc_in(b)`: the stored angular acceleration, or the time
/// derivative of the angular velocity in `b`.
pub fn ang_acc_in<K: Kinematics>(
    k: &mut K,
    a: &K::Frame,
    b: &K::Frame,
) -> Result<K::Vector, K::Err> {
    if let Some(v) = k.ang_edge(a, b, true)? {
        return Ok(v);
    }
    let w = ang_vel_in(k, a, b)?;
    dt(k, &w, b, 1)
}

/// `a.set_ang_vel(b, v)` (or `set_ang_acc`): `v` stored from `a` to `b`
/// and `-v` back.
pub fn set_ang<K: Kinematics>(
    k: &mut K,
    a: &K::Frame,
    b: &K::Frame,
    v: K::Vector,
    acc: bool,
) -> Result<(), K::Err> {
    let n = k.v_neg(&v)?;
    k.set_ang_edge(a, b, v, acc)?;
    k.set_ang_edge(b, a, n, acc)
}

/// The substitutions `express(..., variables=True)` makes: the variable
/// maps into `frame` of the frames whose coordinates appear.
fn coordinate_map<K: Kinematics>(
    k: &mut K,
    col: Option<&K::Col>,
    scalar: Option<&Expr>,
    frame: &K::Frame,
) -> Result<Vec<(Expr, Expr)>, K::Err> {
    let mut map = Vec::new();
    for f in k.coordinate_frames(col, scalar, frame)? {
        let m = k.variable_map(&f, frame)?;
        update(&mut map, m);
    }
    Ok(map)
}

/// `express(col, frame, variables=True)` of a measure-number column.
pub fn express_col<K: Kinematics>(
    k: &mut K,
    col: &K::Col,
    frame: &K::Frame,
) -> Result<K::Col, K::Err> {
    let map = coordinate_map(k, Some(col), None, frame)?;
    k.c_subs(col, &map)
}

/// `express(e, frame, variables=True)` of a scalar.
pub fn express_scalar<K: Kinematics>(
    k: &mut K,
    e: &Expr,
    frame: &K::Frame,
) -> Result<Expr, K::Err> {
    let map = coordinate_map(k, None, Some(e), frame)?;
    k.s_subs(e, &map)
}

/// `express(v, frame, variables=True)` of a Vector: the coordinate symbols
/// of every term's frame replaced by those of `frame`, then the Vector
/// expressed in `frame`.
pub fn express_vector_variables<K: Kinematics>(
    k: &mut K,
    v: &K::Vector,
    frame: &K::Frame,
) -> Result<K::Vector, K::Err> {
    let mut map = Vec::new();
    for (_, f) in k.v_terms(v)? {
        let m = k.variable_map(&f, frame)?;
        update(&mut map, m);
    }
    let mut terms = Vec::new();
    for (col, f) in k.v_terms(v)? {
        terms.push((k.c_subs(&col, &map)?, f));
    }
    let v = k.v_new(terms)?;
    k.v_express(&v, frame)
}

/// `time_derivative(v, frame, order)` of a Vector (`v.dt(frame)` for
/// order 1): a term in `frame` differentiated (its coordinates expressed
/// in `frame` first), any other the derivative in its own frame plus the
/// transport term `w ^ v`.
pub fn dt<K: Kinematics>(
    k: &mut K,
    v: &K::Vector,
    frame: &K::Frame,
    order: u64,
) -> Result<K::Vector, K::Err> {
    let mut v = v.clone();
    for _ in 0..order {
        let t = k.time()?;
        let mut out = Vec::new();
        for (col, f) in k.v_terms(&v)? {
            if k.same(&f, frame) {
                let col = express_col(k, &col, frame)?;
                out.push((k.c_diff(&col, &t)?, frame.clone()));
            } else {
                let single = k.v_new(vec![(col, f.clone())])?;
                let d = dt(k, &single, &f, 1)?;
                let w = ang_vel_in(k, &f, frame)?;
                let spin = k.v_cross(&w, &single)?;
                let sum = k.v_add(&d, &spin)?;
                out.extend(k.v_terms(&sum)?);
            }
        }
        v = k.v_new(out)?;
    }
    Ok(v)
}

/// `time_derivative(e, frame, order)` of a scalar.
pub fn dt_scalar<K: Kinematics>(
    k: &mut K,
    e: &Expr,
    frame: &K::Frame,
    order: &Expr,
) -> Result<Expr, K::Err> {
    let e = express_scalar(k, e, frame)?;
    let t = k.time()?;
    k.s_diff(&e, &t, order)
}

/// `v.diff(var, frame, var_in_dcm)`: the partial derivative in `frame`.
pub fn diff<K: Kinematics>(
    k: &mut K,
    v: &K::Vector,
    var: &Expr,
    frame: &K::Frame,
    var_in_dcm: bool,
) -> Result<K::Vector, K::Err> {
    let mut out = Vec::new();
    for (col, f) in k.v_terms(v)? {
        if k.same(&f, frame) || !var_in_dcm || k.dcm_constant(frame, &f, var)? {
            out.push((k.c_diff(&col, var)?, f));
        } else {
            let single = k.v_new(vec![(col, f)])?;
            let e = k.v_express(&single, frame)?;
            let Some((first, _)) = k.v_terms(&e)?.into_iter().next() else {
                return Err(k.index_error("list index out of range"));
            };
            let d = k.c_diff(&first, var)?;
            let r = k.v_new(vec![(d, frame.clone())])?;
            out.extend(k.v_terms(&r)?);
        }
    }
    k.v_new(out)
}

/// The angular velocity `rate * unit` of an orientation about an axis.
fn store_velocity<K: Kinematics>(
    k: &mut K,
    child: &K::Frame,
    parent: &K::Frame,
    w: K::Vector,
) -> Result<(), K::Err> {
    let n = k.v_neg(&w)?;
    k.set_ang_edge(child, parent, w, false)?;
    k.set_ang_edge(parent, child, n, false)?;
    k.clear_variable_maps(child)
}

/// `child.orient_axis(parent, axis, angle)` (`axis` a Vector).
pub fn orient_axis<K: Kinematics>(
    k: &mut K,
    child: &K::Frame,
    parent: &K::Frame,
    axis: &K::Vector,
    theta: &Expr,
) -> Result<(), K::Err> {
    let d = dt(k, axis, parent, 1)?;
    if !k.v_is_zero(&d)? {
        return Err(Error::InvalidArgument("Axis cannot be time-varying.".into()).into());
    }
    let unit = k.v_express(axis, parent)?;
    let unit = k.v_normalize(&unit)?;
    let Some((col, _)) = k.v_terms(&unit)?.into_iter().next() else {
        return Err(k.index_error("list index out of range"));
    };
    let u = k.c_entries(&col)?;
    let c = k.context();
    let dcm = c.pv_axis_dcm(&u, theta)?;
    k.orient_dcm(child, parent, dcm)?;
    let t = k.time()?;
    let rate = c.diff1(theta, &t)?;
    let unit = k.v_express(axis, parent)?;
    let unit = k.v_normalize(&unit)?;
    let w = k.v_scale(&unit, &rate)?;
    store_velocity(k, child, parent, w)
}

/// `child.orient_body_fixed(parent, angles, order)` (or, with `space`,
/// `orient_space_fixed`), the angles and axes already parsed.
pub fn orient_consecutive<K: Kinematics>(
    k: &mut K,
    child: &K::Frame,
    parent: &K::Frame,
    angles: &[Expr],
    axes: &[usize],
    space: bool,
) -> Result<(), K::Err> {
    let c = k.context();
    let t = k.time()?;
    let (dcm, col) = c.pv_consecutive(angles, axes, space, &t)?;
    k.orient_dcm(child, parent, dcm)?;
    let mut w: Option<K::Vector> = None;
    for (i, s) in col.iter().enumerate() {
        let axis = k.v_axis(child, i)?;
        let part = k.v_scale(&axis, s)?;
        w = Some(match w {
            None => part,
            Some(acc) => k.v_add(&acc, &part)?,
        });
    }
    store_velocity(k, child, parent, w.expect("three components"))
}

/// `frame._w_diff_dcm(other)`: the angular velocity of `frame` in
/// `other` from the time derivative of `other.dcm(frame)`, `D' * D.T`'s
/// entries 7, 2 and 3 expanded and simplified, along `other`'s axes.
pub fn w_diff_dcm<K: Kinematics>(
    k: &mut K,
    frame: &K::Frame,
    other: &K::Frame,
) -> Result<K::Vector, K::Err> {
    let c = k.context();
    let t = k.time()?;
    let one = c.one();
    let (rows, cols, entries) = k.dcm_entries(other, frame)?;
    let m = crate::matrix_data::Matrix::new(rows, cols, entries);
    let d = m
        .data
        .iter()
        .map(|e| k.s_diff(e, &t, &one))
        .collect::<Result<Vec<_>, _>>()?;
    let w = c.matrix_multiply(
        &crate::matrix_data::Matrix::new(rows, cols, d),
        &m.transpose(),
        None,
    );
    let mut values = Vec::with_capacity(3);
    for i in [7, 2, 3] {
        let entry = w
            .data
            .get(i)
            .ok_or_else(|| Error::Index("index out of range".into()))?;
        let e = k.s_expand(entry)?;
        values.push(k.s_trigsimp(&e)?);
    }
    let col = k.c_new(values)?;
    k.v_new(vec![(col, other.clone())])
}

/// `child.orient_quaternion(parent, q)`.
pub fn orient_quaternion<K: Kinematics>(
    k: &mut K,
    child: &K::Frame,
    parent: &K::Frame,
    q: &[Expr],
) -> Result<(), K::Err> {
    let c = k.context();
    let t = k.time()?;
    let (dcm, w) = c.pv_quaternion(q, &t, |op, a, b| k.s_arith(op, a, b))?;
    k.orient_dcm(child, parent, dcm)?;
    let col = k.c_new(w)?;
    let w = k.v_new(vec![(col, child.clone())])?;
    store_velocity(k, child, parent, w)
}

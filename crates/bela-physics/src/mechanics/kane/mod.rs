//! `KanesMethod._form_fr` and `KanesMethod._form_frstar`: the generalized
//! active and inertia forces, in the order of SymPy's code (so the same
//! expressions are built).
//!
//! The steps run over a [`Kane`] implementation: the Python bindings
//! implement it over `RigidBody`, `Particle`, `Vector` and `Dyadic`
//! objects; [`crate::vector::FrameGraph`] is the engine's own.
//! Matrices are the engine's (`MutableDenseMatrix` arithmetic).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
pub mod linearizer;

use crate::matrix_data::Matrix;
use crate::vector::kinematics::{ang_acc_in, ang_vel_in, partial_velocities};
use crate::vector::point::{acc, vel};
use crate::vector::{Kinematics, Points};
use crate::{Context, Error, Expr};

/// A substitution dict, `(key, value)` in insertion order.
pub type Map = Vec<(Expr, Expr)>;

/// The velocities and the forces of a load list (`_f_list_parser`).
pub type Parsed<K> = (
    Vec<<K as Kinematics>::Vector>,
    Vec<<K as Kinematics>::Vector>,
);

/// The parts of a body `KanesMethod` reads.
pub enum BodyParts<K: Kane + ?Sized> {
    /// A `RigidBody`: `mass`, `central_inertia`, `masscenter`, `frame`.
    Rigid {
        mass: Expr,
        inertia: K::Dyadic,
        masscenter: K::Point,
        frame: K::Frame,
    },
    /// A `Particle`: `mass`, `point`.
    Particle { mass: Expr, point: K::Point },
}

/// The bodies, Vectors and Dyadics of a mechanical system.
pub trait Kane: Points {
    /// A Dyadic.
    type Dyadic: Clone;
    /// A body (`RigidBody` or `Particle`, or anything else in a list).
    type Body;
    /// A load list (`KanesMethod`'s `forcelist`).
    type Loads;

    /// The parts of `b`; SymPy's `TypeError` for something else.
    fn body(&mut self, b: &Self::Body) -> Result<BodyParts<Self>, Self::Err>;
    /// `_f_list_parser(loads, frame)`: the velocities of the points and
    /// frames the loads act on, and the forces and torques.
    fn parse_loads(
        &mut self,
        loads: &Self::Loads,
        frame: &Self::Frame,
    ) -> Result<Parsed<Self>, Self::Err>;
    /// `msubs(e, map)` of a scalar.
    fn s_msubs(&mut self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr, Self::Err>;
    /// `msubs(v, map)` of a Vector.
    fn v_msubs(
        &mut self,
        v: &Self::Vector,
        map: &[(Expr, Expr)],
    ) -> Result<Self::Vector, Self::Err>;
    /// `msubs(d, map)` of a Dyadic.
    fn d_msubs(
        &mut self,
        d: &Self::Dyadic,
        map: &[(Expr, Expr)],
    ) -> Result<Self::Dyadic, Self::Err>;
    /// `a.dot(b)` of Vectors.
    fn v_dot(&mut self, a: &Self::Vector, b: &Self::Vector) -> Result<Expr, Self::Err>;
    /// `d.dot(v)`.
    fn d_dot(&mut self, d: &Self::Dyadic, v: &Self::Vector) -> Result<Self::Vector, Self::Err>;
    /// `d.dt(frame)`.
    fn d_dt(&mut self, d: &Self::Dyadic, f: &Self::Frame) -> Result<Self::Dyadic, Self::Err>;
    /// `_check_frame(f)` of `Vector.diff`: SymPy's `TypeError` for
    /// something other than a frame.
    fn check_frame(&mut self, f: &Self::Frame) -> Result<(), Self::Err> {
        let _ = f;
        Ok(())
    }
}

/// The state of a `KanesMethod` the forces are formed from.
pub struct KaneState<'a> {
    /// `u`, the generalized speeds (independent then dependent).
    pub u: &'a [Expr],
    /// `_udot`.
    pub udot: &'a [Expr],
    /// `_uaux`, the auxiliary speeds.
    pub uaux: &'a [Expr],
    /// `_qdot_u_map` (`None` without kinematic differential equations).
    pub qdot_u_map: Option<&'a [(Expr, Expr)]>,
    /// `len(_udep)` and `_Ars` (`len(_udep)` rows by `len(u) - len(_udep)`).
    pub dependent: Option<(usize, &'a Matrix)>,
}

/// `_qdot_u_map` as `msubs` reads it: `None` raises (`dict.update(None)`).
fn qdot_map<'a>(s: &KaneState<'a>) -> crate::Result<&'a [(Expr, Expr)]> {
    s.qdot_u_map
        .ok_or_else(|| Error::Type("'NoneType' object is not iterable".into()))
}

/// `{k: 0 for k in keys}`.
fn zero_map(c: &Context, keys: &[Expr]) -> Map {
    keys.iter().map(|k| (k.clone(), c.zero())).collect()
}

/// `M[:p, 0] + Ars.T * M[p:o, 0]` of a column (or the rows of a square
/// matrix) when there are dependent speeds.
fn reduce(c: &Context, m: Matrix, dep: Option<(usize, &Matrix)>) -> Matrix {
    let Some((ndep, ars)) = dep else {
        return m;
    };
    let p = m.rows - ndep;
    let top = Matrix::new(p, m.cols, m.data[..p * m.cols].to_vec());
    let bottom = Matrix::new(ndep, m.cols, m.data[p * m.cols..].to_vec());
    let prod = c.matrix_multiply(&ars.transpose(), &bottom, None);
    c.matrix_add(&top, &prod)
}

/// `msubs(M, map)` of a matrix: each entry.
fn msubs_matrix<K: Kane>(k: &mut K, m: &Matrix, map: &[(Expr, Expr)]) -> Result<Matrix, K::Err> {
    let data = m
        .data
        .iter()
        .map(|e| k.s_msubs(e, map))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Matrix::new(m.rows, m.cols, data))
}

/// `KanesMethod._form_fr(fl)` (the arguments checked): `Fr`, a column.
pub fn form_fr<K: Kane>(
    k: &mut K,
    inertial: &K::Frame,
    loads: &K::Loads,
    s: &KaneState<'_>,
) -> Result<Matrix, K::Err> {
    let c = k.context();
    let (vels, forces) = k.parse_loads(loads, inertial)?;
    let msubs_all = |k: &mut K, vs: Vec<K::Vector>| -> Result<Vec<K::Vector>, K::Err> {
        vs.iter().map(|v| k.v_msubs(v, qdot_map(s)?)).collect()
    };
    let vels = msubs_all(k, vels)?;
    let forces = msubs_all(k, forces)?;
    let o = s.u.len();
    let partials = partial_velocities(k, &vels, s.u)?;
    let mut fr = Vec::with_capacity(o);
    for i in 0..o {
        // `sum(...)`, from the integer 0.
        let mut sum = c.zero();
        for (part, f) in partials.iter().zip(&forces) {
            let d = k.v_dot(&part[i], f)?;
            sum = c.py_add(&sum, &d)?;
        }
        fr.push(sum);
    }
    Ok(reduce(&c, Matrix::new(o, 1, fr), s.dependent))
}

/// What `_form_frstar` computes: `Fr*`, and the mass matrix and the
/// remaining (non-mass-matrix) terms (`_k_d` and the `nonMM` of `_f_d`).
pub struct FrStar {
    pub frstar: Matrix,
    pub mass_matrix: Matrix,
    pub non_mass: Matrix,
}

/// `KanesMethod._form_frstar(bl)` (the list checked to be iterable).
pub fn form_frstar<K: Kane>(
    k: &mut K,
    inertial: &K::Frame,
    bodies: &[K::Body],
    s: &KaneState<'_>,
) -> Result<FrStar, K::Err> {
    let c = k.context();
    let t = k.time()?;
    let n = inertial;
    let udz = zero_map(&c, s.udot);
    let uaz = zero_map(&c, s.uaux);
    let uadot = s
        .uaux
        .iter()
        .map(|u| c.derivative(u, &[(t.clone(), c.one())], true))
        .collect::<crate::Result<Vec<_>>>()?;
    let uadz = zero_map(&c, &uadot);
    // {qd.diff(t): ud.diff(t).xreplace(map)} updated by the map itself.
    let map = s
        .qdot_u_map
        .ok_or_else(|| Error::Attribute("'NoneType' object has no attribute 'items'".into()))?;
    let mut qddmap: Map = Vec::with_capacity(2 * map.len());
    let xmap: crate::hash::ExprMap<Expr> = map.iter().cloned().collect();
    for (qd, ud) in map {
        let key = c.derivative(qd, &[(t.clone(), c.one())], true)?;
        let val = c.derivative(ud, &[(t.clone(), c.one())], true)?;
        let val = crate::subs::xreplace_user(&[val], &xmap)?.remove(0);
        set(&mut qddmap, key, val);
    }
    for (key, val) in map {
        set(&mut qddmap, key.clone(), val.clone());
    }
    let mut parts = Vec::with_capacity(bodies.len());
    let mut partials = Vec::with_capacity(bodies.len());
    for b in bodies {
        let p = k.body(b)?;
        let vlist = match &p {
            BodyParts::Rigid {
                masscenter, frame, ..
            } => vec![vel(k, masscenter, n)?, ang_vel_in(k, frame, n)?],
            BodyParts::Particle { point, .. } => vec![vel(k, point, n)?],
        };
        let vlist = vlist
            .iter()
            .map(|v| k.v_msubs(v, map))
            .collect::<Result<Vec<_>, _>>()?;
        partials.push(partial_velocities(k, &vlist, s.u)?);
        parts.push(p);
    }
    let o = s.u.len();
    let mut mm = vec![c.zero(); o * o];
    let mut nonmm = vec![c.zero(); o];
    let add = |k: &mut K, slot: &mut Expr, x: Expr| -> Result<(), K::Err> {
        let _ = k;
        *slot = c.py_add(slot, &x)?;
        Ok(())
    };
    for (body, part) in parts.iter().zip(&partials) {
        let pvel = &part[0];
        match body {
            BodyParts::Rigid {
                mass,
                inertia,
                masscenter,
                frame,
            } => {
                let m = k.s_msubs(mass, &uaz)?;
                let i = k.d_msubs(inertia, &uaz)?;
                let v = vel(k, masscenter, n)?;
                let v = k.v_msubs(&v, &uaz)?;
                let w = ang_vel_in(k, frame, n)?;
                let omega = k.v_msubs(&w, &uaz)?;
                let a = acc(k, masscenter, n)?;
                let a = k.v_msubs(&a, &udz)?;
                let a = k.v_msubs(&a, &uaz)?;
                // M.diff(t) * vel + M * acc
                let dm = c.derivative(&m, &[(t.clone(), c.one())], true)?;
                let f1 = k.v_scale(&v, &dm)?;
                let f2 = k.v_scale(&a, &m)?;
                let inertial_force = k.v_add(&f1, &f2)?;
                // (I.dt(F) & omega) + msubs(I & F.ang_acc_in(N), udz)
                //  + (omega ^ (I & omega)), then msubs(..., uaz)
                let idt = k.d_dt(&i, frame)?;
                let t1 = k.d_dot(&idt, &omega)?;
                let alpha = ang_acc_in(k, frame, n)?;
                let t2 = k.d_dot(&i, &alpha)?;
                let t2 = k.v_msubs(&t2, &udz)?;
                let torque = k.v_add(&t1, &t2)?;
                let iw = k.d_dot(&i, &omega)?;
                let t3 = k.v_cross(&omega, &iw)?;
                let torque = k.v_add(&torque, &t3)?;
                let inertial_torque = k.v_msubs(&torque, &uaz)?;
                let pang = &part[1];
                for j in 0..o {
                    let tmp_vel = k.v_msubs(&pvel[j], &uaz)?;
                    let ip = k.d_dot(&i, &pang[j])?;
                    let tmp_ang = k.v_msubs(&ip, &uaz)?;
                    for kk in 0..o {
                        let d = k.v_dot(&tmp_vel, &pvel[kk])?;
                        let x = c.py_mul(&m, &d)?;
                        add(k, &mut mm[j * o + kk], x)?;
                        let x = k.v_dot(&tmp_ang, &pang[kk])?;
                        add(k, &mut mm[j * o + kk], x)?;
                    }
                    let x = k.v_dot(&inertial_force, &pvel[j])?;
                    add(k, &mut nonmm[j], x)?;
                    let x = k.v_dot(&inertial_torque, &pang[j])?;
                    add(k, &mut nonmm[j], x)?;
                }
            }
            BodyParts::Particle { mass, point } => {
                let m = k.s_msubs(mass, &uaz)?;
                let v = vel(k, point, n)?;
                let v = k.v_msubs(&v, &uaz)?;
                let a = acc(k, point, n)?;
                let a = k.v_msubs(&a, &udz)?;
                let a = k.v_msubs(&a, &uaz)?;
                let dm = c.derivative(&m, &[(t.clone(), c.one())], true)?;
                let f1 = k.v_scale(&v, &dm)?;
                let f2 = k.v_scale(&a, &m)?;
                let inertial_force = k.v_add(&f1, &f2)?;
                for j in 0..o {
                    let temp = k.v_msubs(&pvel[j], &uaz)?;
                    for kk in 0..o {
                        let d = k.v_dot(&temp, &pvel[kk])?;
                        let x = c.py_mul(&m, &d)?;
                        add(k, &mut mm[j * o + kk], x)?;
                    }
                    let x = k.v_dot(&inertial_force, &pvel[j])?;
                    add(k, &mut nonmm[j], x)?;
                }
            }
        }
    }
    // MM = msubs(msubs(MM, qddmap), uaz)
    let mm = Matrix::new(o, o, mm);
    let mm = msubs_matrix(k, &mm, &qddmap)?;
    let mm = msubs_matrix(k, &mm, &uaz)?;
    // nonMM = msubs(msubs(nonMM, qddmap), udz, uadz, uaz)
    let nonmm = msubs_matrix(k, &Matrix::new(o, 1, nonmm), &qddmap)?;
    let mut merged = udz.clone();
    for (key, val) in uadz.iter().chain(&uaz) {
        set(&mut merged, key.clone(), val.clone());
    }
    let nonmm = msubs_matrix(k, &nonmm, &merged)?;
    // fr_star = -(MM*msubs(Matrix(self._udot), uadz) + nonMM)
    let udot = msubs_matrix(k, &Matrix::new(s.udot.len(), 1, s.udot.to_vec()), &uadz)?;
    if mm.cols != udot.rows {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: ({}, {}) * ({}, {}).",
            mm.rows, mm.cols, udot.rows, udot.cols
        ))
        .into());
    }
    let prod = c.matrix_multiply(&mm, &udot, None);
    let sum = c.matrix_add(&prod, &nonmm);
    let frstar = c.matrix_scalar_mul(&sum, &c.integer(-1), false);
    Ok(FrStar {
        frstar: reduce(&c, frstar, s.dependent),
        mass_matrix: reduce(&c, mm, s.dependent),
        non_mass: reduce(&c, nonmm, s.dependent),
    })
}

/// `-(Fr - nonMM)`: `KanesMethod._f_d`.
pub fn forcing_d(c: &Context, fr: &Matrix, non_mass: &Matrix) -> Matrix {
    let neg = c.matrix_scalar_mul(non_mass, &c.integer(-1), false);
    let diff = c.matrix_add(fr, &neg);
    c.matrix_scalar_mul(&diff, &c.integer(-1), false)
}

/// `d[key] = val` of an insertion-ordered dict.
fn set(d: &mut Map, key: Expr, val: Expr) {
    match d.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = val,
        None => d.push((key, val)),
    }
}

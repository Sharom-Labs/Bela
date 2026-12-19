//! `KanesMethod` over the engine's own [`FrameGraph`]: Dyadics, particles
//! and rigid bodies, loads, the kinematic differential equations and
//! `kanes_equations`, each in the order of SymPy's code.
use super::kane::{self, BodyParts, Kane, KaneState, Map};
use super::msubs::{Crawl, msubs_native};
use crate::hash::ExprMap;
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;
use crate::vector::kinematics::{ang_vel_in, dt};
use crate::vector::point::vel;
use crate::vector::{FrameGraph, FrameId, Kinematics, PointId, Terms};
use crate::{Compound, Context, Error, Expr, Node, Result};
use bela_matrix::prelude::CalculusContext as _;
use bela_matrix::prelude::DetContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// One term of a Dyadic: `coeff * (a | b)`, `a` and `b` unit vectors
/// (frame, axis).
#[derive(Clone, Debug)]
pub struct DTerm {
    pub coeff: Expr,
    pub a: (FrameId, usize),
    pub b: (FrameId, usize),
}

/// A Dyadic's terms (`Dyadic.args`).
pub type Dyadic = Vec<DTerm>;

/// A body of a [`FrameGraph`] system.
#[derive(Clone, Debug)]
pub enum Body {
    /// `Particle(name, point, mass)`.
    Particle { point: PointId, mass: Expr },
    /// `RigidBody(name, masscenter, frame, mass, (inertia, masscenter))`.
    Rigid {
        masscenter: PointId,
        frame: FrameId,
        mass: Expr,
        inertia: Dyadic,
    },
}

/// A load: a force at a point or a torque on a frame (`(Point, Vector)`
/// or `(ReferenceFrame, Vector)`).
#[derive(Clone, Debug)]
pub enum Load {
    Force(PointId, Terms<FrameId>),
    Torque(FrameId, Terms<FrameId>),
}

const AXES: [&str; 3] = ["x", "y", "z"];

impl FrameGraph {
    /// `str(unit)`, which `Dyadic.__init__` merges terms by.
    fn unit_name(&self, u: (FrameId, usize)) -> String {
        format!("{}.{}", self.name(u.0), AXES[u.1])
    }

    /// `Dyadic(terms)`: terms of the same unit pair summed, zero terms
    /// dropped.
    fn dyadic(&self, terms: Vec<DTerm>) -> Result<Dyadic> {
        let mut out: Dyadic = Vec::with_capacity(terms.len());
        for t in terms {
            let (a, b) = (self.unit_name(t.a), self.unit_name(t.b));
            match out
                .iter_mut()
                .find(|o| self.unit_name(o.a) == a && self.unit_name(o.b) == b)
            {
                Some(o) => o.coeff = self.context().py_add(&o.coeff, &t.coeff)?,
                None => out.push(t),
            }
        }
        let zero = self.context().zero();
        out.retain(|t| t.coeff != zero);
        Ok(out)
    }

    /// `s * d`.
    fn d_scale(&self, d: &Dyadic, s: &Expr) -> Result<Dyadic> {
        let terms = d
            .iter()
            .map(|t| {
                Ok(DTerm {
                    coeff: self.context().py_mul(s, &t.coeff)?,
                    ..t.clone()
                })
            })
            .collect::<Result<Vec<_>>>()?;
        self.dyadic(terms)
    }

    /// `a + b`.
    fn d_add(&self, a: &Dyadic, b: &Dyadic) -> Result<Dyadic> {
        self.dyadic(a.iter().chain(b).cloned().collect())
    }

    /// `v | w`: `Vector.outer`, term by term and axis by axis.
    fn outer(&self, v: &Terms<FrameId>, w: &Terms<FrameId>) -> Result<Dyadic> {
        let mut ol: Dyadic = Vec::new();
        for a in v {
            for b in w {
                for i in 0..3 {
                    for j in 0..3 {
                        let coeff = self.context().py_mul(&a.col[i], &b.col[j])?;
                        let one = self.dyadic(vec![DTerm {
                            coeff,
                            a: (a.frame, i),
                            b: (b.frame, j),
                        }])?;
                        ol = self.d_add(&ol, &one)?;
                    }
                }
            }
        }
        Ok(ol)
    }

    /// A unit vector as a Vector.
    fn unit(&mut self, u: (FrameId, usize)) -> Result<Terms<FrameId>> {
        self.v_axis(&u.0, u.1)
    }

    /// `inertia(frame, ixx, iyy, izz, ixy, iyz, izx)`.
    pub fn inertia(&self, frame: FrameId, i: [Expr; 6]) -> Result<Dyadic> {
        let [ixx, iyy, izz, ixy, iyz, izx] = i;
        let entries = [
            (ixx, 0, 0),
            (ixy.clone(), 0, 1),
            (izx.clone(), 0, 2),
            (ixy, 1, 0),
            (iyy, 1, 1),
            (iyz.clone(), 1, 2),
            (izx, 2, 0),
            (iyz, 2, 1),
            (izz, 2, 2),
        ];
        let mut ol = Vec::new();
        for (coeff, a, b) in entries {
            // `coeff * (frame.a | frame.b)`
            let unit = self.dyadic(vec![DTerm {
                coeff: self.context().one(),
                a: (frame, a),
                b: (frame, b),
            }])?;
            ol = self.d_add(&ol, &self.d_scale(&unit, &coeff)?)?;
        }
        Ok(ol)
    }

    /// `msubs(v, map)` of a Vector: `v.applyfunc(...)`, each column.
    fn v_msubs_native(
        &mut self,
        v: &Terms<FrameId>,
        map: &ExprMap<Expr>,
    ) -> Result<Terms<FrameId>> {
        let mut crawl = Crawl::new(map.clone());
        let terms = v
            .iter()
            .map(|t| {
                Ok((
                    t.col
                        .iter()
                        .map(|e| crawl.apply_native(e))
                        .collect::<Result<Vec<_>>>()?,
                    t.frame,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        self.v_new(terms)
    }
}

fn expr_map(map: &[(Expr, Expr)]) -> ExprMap<Expr> {
    map.iter().cloned().collect()
}

impl Kane for FrameGraph {
    type Dyadic = Dyadic;
    type Body = Body;
    type Loads = Vec<Load>;

    fn body(&mut self, b: &Body) -> Result<BodyParts<Self>> {
        Ok(match b {
            Body::Particle { point, mass } => BodyParts::Particle {
                mass: mass.clone(),
                point: *point,
            },
            Body::Rigid {
                masscenter,
                frame,
                mass,
                inertia,
            } => BodyParts::Rigid {
                mass: mass.clone(),
                inertia: inertia.clone(),
                masscenter: *masscenter,
                frame: *frame,
            },
        })
    }

    fn parse_loads(
        &mut self,
        loads: &Vec<Load>,
        frame: &FrameId,
    ) -> Result<(Vec<Terms<FrameId>>, Vec<Terms<FrameId>>)> {
        let mut vels = Vec::with_capacity(loads.len());
        let mut forces = Vec::with_capacity(loads.len());
        for l in loads {
            match l {
                Load::Torque(f, v) => {
                    vels.push(ang_vel_in(self, f, frame)?);
                    forces.push(v.clone());
                }
                Load::Force(p, v) => {
                    vels.push(vel(self, p, frame)?);
                    forces.push(v.clone());
                }
            }
        }
        Ok((vels, forces))
    }

    fn s_msubs(&mut self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr> {
        msubs_native(e, &expr_map(map))
    }

    fn v_msubs(&mut self, v: &Terms<FrameId>, map: &[(Expr, Expr)]) -> Result<Terms<FrameId>> {
        self.v_msubs_native(v, &expr_map(map))
    }

    fn d_msubs(&mut self, d: &Dyadic, map: &[(Expr, Expr)]) -> Result<Dyadic> {
        // `Dyadic.applyfunc`: `out += f(a) * (b | c)`.
        let map = expr_map(map);
        let mut out = Vec::new();
        for t in d {
            let (a, b) = (self.unit(t.a)?, self.unit(t.b)?);
            let unit = self.outer(&a, &b)?;
            let part = self.d_scale(&unit, &msubs_native(&t.coeff, &map)?)?;
            out = self.d_add(&out, &part)?;
        }
        Ok(out)
    }

    fn v_dot(&mut self, a: &Terms<FrameId>, b: &Terms<FrameId>) -> Result<Expr> {
        let c = self.context().clone();
        c.pv_dot(self, a, b)
    }

    fn d_dot(&mut self, d: &Dyadic, v: &Terms<FrameId>) -> Result<Terms<FrameId>> {
        // `ol += v[0] * v[1] * (v[2].dot(other))`
        let mut ol = self.v_zero()?;
        for t in d {
            let a = self.unit(t.a)?;
            let a = self.v_scale(&a, &t.coeff)?;
            let b = self.unit(t.b)?;
            let s = self.v_dot(&b, v)?;
            let part = self.v_scale(&a, &s)?;
            ol = self.v_add(&ol, &part)?;
        }
        Ok(ol)
    }

    fn d_dt(&mut self, d: &Dyadic, f: &FrameId) -> Result<Dyadic> {
        // `time_derivative(d, frame)`.
        let t = FrameGraph::time(self).clone();
        let mut ol = Vec::new();
        for term in d {
            let (a, b) = (self.unit(term.a)?, self.unit(term.b)?);
            let c = FrameGraph::context(self).clone();
            let dc = c.derivative(&term.coeff, &[(t.clone(), c.one())], true)?;
            let ab = self.outer(&a, &b)?;
            ol = self.d_add(&ol, &self.d_scale(&ab, &dc)?)?;
            let da = dt(self, &a, f, 1)?;
            let p = self.outer(&da, &b)?;
            ol = self.d_add(&ol, &self.d_scale(&p, &term.coeff)?)?;
            let db = dt(self, &b, f, 1)?;
            let p = self.outer(&a, &db)?;
            ol = self.d_add(&ol, &self.d_scale(&p, &term.coeff)?)?;
        }
        Ok(ol)
    }
}

/// `find_dynamicsymbols(e)`: the undefined functions of time alone and
/// their derivatives in `es`.
pub(crate) fn dynamicsymbols(c: &Context, es: &[Expr], t: &Expr) -> Vec<Expr> {
    post_order(es)
        .into_iter()
        .filter(|e| {
            let candidate = match e.node() {
                Node::Apply(h, _) => h.is_undefined(),
                Node::Compound(Compound::Derivative, _) => true,
                _ => false,
            };
            candidate && {
                let free = c.free_symbols(e);
                free.len() == 1 && free.contains(t)
            }
        })
        .collect()
}

/// The equations of motion of `KanesMethod(frame, q_ind=q, u_ind=u,
/// kd_eqs=kdes)` from `kanes_equations(bodies, loads)` (no constraints or
/// auxiliary speeds; `loads` empty for `None`).
pub struct KaneEquations {
    pub fr: Matrix,
    pub frstar: Matrix,
    pub mass_matrix: Matrix,
    pub forcing: Matrix,
    /// `_f_d`, `-forcing` (before the negation).
    pub f_d: Matrix,
    /// `q`, `u`, `_qdot` and `_udot` as columns.
    pub q: Matrix,
    pub u: Matrix,
    pub qdot: Matrix,
    pub udot: Matrix,
    /// `_f_k`, `_k_ku` and `_k_kqdot` (`Matrix()` without kinematic
    /// differential equations).
    pub f_k: Matrix,
    pub k_ku: Matrix,
    pub k_kqdot: Matrix,
}

impl KaneEquations {
    /// `to_linearizer()` of these equations (no constraints or auxiliary
    /// speeds).
    pub fn linearizer_inputs(
        &self,
        c: &Context,
        t: &Expr,
    ) -> Result<crate::mechanics::linearize::Inputs> {
        let empty = Matrix::new(0, 0, vec![]);
        let s = kane::linearizer::KaneLinearizerState {
            fr: Some(&self.fr),
            frstar: Some(&self.frstar),
            f_h: &empty,
            f_nh: &empty,
            k_nh: &empty,
            f_dnh: &empty,
            k_dnh: &empty,
            f_k: &self.f_k,
            k_ku: &self.k_ku,
            k_kqdot: &self.k_kqdot,
            k_d: &self.mass_matrix,
            f_d: &self.f_d,
            q: &self.q,
            u: &self.u,
            qdot: &self.qdot,
            udot: &self.udot,
            qdep: &empty,
            udep: &empty,
            uaux: &empty,
        };
        kane::linearizer::linearizer_inputs(&mut kane::linearizer::NativeZeroSubs, c, t, &s)
    }
}

/// `KanesMethod(...)` then `kanes_equations(bodies, loads)` with the LU
/// solver, over `g`.
pub fn kanes_equations(
    g: &mut FrameGraph,
    frame: FrameId,
    q: &[Expr],
    u: &[Expr],
    kdes: &[Expr],
    bodies: &[Body],
    loads: &[Load],
) -> Result<KaneEquations> {
    let c = FrameGraph::context(g).clone();
    let t = FrameGraph::time(g).clone();
    let d1 = |e: &Expr| c.derivative(e, &[(t.clone(), c.one())], true);
    let qdot = q.iter().map(d1).collect::<Result<Vec<_>>>()?;
    let udot = u.iter().map(d1).collect::<Result<Vec<_>>>()?;
    let empty = || Matrix::new(0, 0, vec![]);
    let (map, f_k, k_ku, k_kqdot) = if kdes.is_empty() {
        (None, empty(), empty(), empty())
    } else {
        let (map, f_k, k_ku) = kindiff(&c, q, &qdot, u, kdes, &t)?;
        (Some(map), f_k, k_ku, Matrix::eye(&c, qdot.len()))
    };
    let state = KaneState {
        u,
        udot: &udot,
        uaux: &[],
        qdot_u_map: map.as_deref(),
        dependent: None,
    };
    let loads = loads.to_vec();
    let fr = kane::form_fr(g, &frame, &loads, &state)?;
    let r = kane::form_frstar(g, &frame, bodies, &state)?;
    let f_d = kane::forcing_d(&c, &fr, &r.non_mass);
    let forcing = c.matrix_scalar_mul(&f_d, &c.integer(-1), false);
    let col = |v: &[Expr]| {
        let n = v.len();
        Matrix::new(n, usize::from(n > 0), v.to_vec())
    };
    Ok(KaneEquations {
        fr,
        frstar: r.frstar,
        mass_matrix: r.mass_matrix,
        forcing,
        f_d,
        q: col(q),
        u: col(u),
        qdot: col(&qdot),
        udot: col(&udot),
        f_k,
        k_ku,
        k_kqdot,
    })
}

/// `_initialize_kindiffeq_matrices(kdes, 'LU')`: `_qdot_u_map`, `_f_k`
/// and `_k_ku`.
fn kindiff(
    c: &Context,
    q: &[Expr],
    qdot: &[Expr],
    u: &[Expr],
    kdes: &[Expr],
    t: &Expr,
) -> Result<(Map, Matrix, Matrix)> {
    if q.len() != kdes.len() {
        return Err(Error::InvalidArgument(
            "There must be an equal number of kinematic differential equations and coordinates."
                .into(),
        ));
    }
    let col = |v: &[Expr]| Matrix::new(v.len(), 1, v.to_vec());
    let kdeqs = col(kdes);
    let k_ku = c.matrix_jacobian(&kdeqs, &col(u))?;
    let k_kqdot = c.matrix_jacobian(&kdeqs, &col(qdot))?;
    let zeros = |v: &[Expr]| -> ExprMap<Expr> { v.iter().map(|k| (k.clone(), c.zero())).collect() };
    let f_k = crate::subs::xreplace_user(&kdeqs.data, &zeros(u))?;
    let f_k = crate::subs::xreplace_user(&f_k, &zeros(qdot))?;
    let f_k = Matrix::new(f_k.len(), 1, f_k);
    // find_dynamicsymbols(k_ku.row_join(k_kqdot).row_join(f_k))
    let mut all = Vec::new();
    for r in 0..kdes.len() {
        all.extend(k_ku.data[r * u.len()..(r + 1) * u.len()].iter().cloned());
        all.extend(
            k_kqdot.data[r * qdot.len()..(r + 1) * qdot.len()]
                .iter()
                .cloned(),
        );
        all.push(f_k.data[r].clone());
    }
    let dyn_syms = dynamicsymbols(c, &all, t);
    let nonlin: Vec<&Expr> = u
        .iter()
        .chain(qdot)
        .filter(|v| dyn_syms.contains(v))
        .collect();
    if !nonlin.is_empty() {
        let names = nonlin
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::InvalidArgument(format!(
            "The provided kinematic differential equations are nonlinear in [{names}]. They must be linear in the generalized speeds and derivatives of the generalized coordinates."
        )));
    }
    let f_k_explicit = c.matrix_lu_solve(&k_kqdot, &f_k)?;
    let k_ku_explicit = c.matrix_lu_solve(&k_kqdot, &k_ku)?;
    // -(k_ku_explicit*u + f_k_explicit)
    let prod = c.matrix_multiply(&k_ku_explicit, &col(u), None);
    let sum = c.matrix_add(&prod, &f_k_explicit);
    let values = c.matrix_scalar_mul(&sum, &c.integer(-1), false);
    let map = qdot.iter().cloned().zip(values.data).collect();
    Ok((map, f_k_explicit, k_ku_explicit))
}

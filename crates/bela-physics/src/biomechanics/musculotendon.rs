//! Musculotendon models (`sympy.physics.biomechanics.musculotendon`): the
//! rigid-tendon, explicit fiber-length and explicit tendon-force
//! formulations of a Hill-type musculotendon, built on a model's
//! characteristic curves.
//!
//! The formulas follow SymPy's step order, so the same expressions are
//! built. Each step is kept under the name of the private attribute SymPy
//! stores it in, so a binding can keep them on the instance.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
use super::{Curve, Ops};
use crate::expr::{Context, Expr, Func};

/// A musculotendon formulation that has dynamics
/// (`MusculotendonFormulation` 0 to 2; the implicit ones are not defined).
#[derive(Clone, Debug)]
pub enum Formulation {
    /// `RIGID_TENDON`: no state of its own.
    RigidTendon,
    /// `FIBER_LENGTH_EXPLICIT`, with the normalized fiber length state
    /// `l_M_tilde_{name}(t)`.
    FiberLengthExplicit { fiber_length: Expr },
    /// `TENDON_FORCE_EXPLICIT`, with the normalized tendon force state
    /// `F_T_tilde_{name}(t)` and the time symbol it depends on.
    TendonForceExplicit { tendon_force: Expr, time: Expr },
}

/// The inputs of a musculotendon model.
pub struct Parameters<'a> {
    pub name: &'a str,
    /// The pathway's length `l_MT`.
    pub length: Expr,
    /// The pathway's extension velocity `v_MT`.
    pub extension_velocity: Expr,
    pub tendon_slack_length: Expr,
    pub peak_isometric_force: Expr,
    pub optimal_fiber_length: Expr,
    pub maximal_fiber_velocity: Expr,
    pub optimal_pennation_angle: Expr,
    pub fiber_damping_coefficient: Expr,
    /// The activation dynamics' activation `a`.
    pub activation: Expr,
    /// Whether the curves take their default constants instead of symbols.
    pub with_defaults: bool,
}

/// The model's characteristic curves (a subclass's `curves`).
pub trait Curves {
    /// The caller's error, which holds the kernel's.
    type Error: From<crate::Error>;
    /// The applied curve: `curve.with_defaults(x)` when `constants` is
    /// `None`, else `curve(x, *constants)`.
    fn apply(
        &mut self,
        curve: Curve,
        x: &Expr,
        constants: Option<&[Expr]>,
    ) -> Result<Expr, Self::Error>;
}

/// A formulation's tendon force, state variables and state equations.
type Parts = (Expr, Vec<Expr>, Vec<Expr>);

/// The dynamics of a formulation.
pub struct Dynamics {
    /// Every intermediate quantity, as `(attribute, value)` in SymPy's
    /// assignment order (a later entry replaces an earlier one).
    pub fields: Vec<(&'static str, Expr)>,
    /// The tendon force `F_T`; the actuator's force is its negation.
    pub tendon_force: Expr,
    /// The model's own state variables.
    pub state_vars: Vec<Expr>,
    /// Their equations of motion.
    pub state_eqns: Vec<Expr>,
    /// The curves' symbolic constants (empty with defaults).
    pub curve_constants: Vec<Expr>,
}

/// The name of a curve's constants (`c_0:n_{tag}_{name}`).
fn constant_tag(curve: Curve) -> &'static str {
    match curve {
        Curve::TendonForceLength | Curve::TendonForceLengthInverse => "fl_T",
        Curve::FiberForceLengthPassive | Curve::FiberForceLengthPassiveInverse => "fl_M_pas",
        Curve::FiberForceLengthActive => "fl_M_act",
        Curve::FiberForceVelocity | Curve::FiberForceVelocityInverse => "fv_M",
    }
}

struct Builder<'a, 'c, C: Curves> {
    o: Ops<'c>,
    p: &'a Parameters<'a>,
    curves: &'a mut C,
    fields: Vec<(&'static str, Expr)>,
    /// The constants of each curve tag, in the order they were made.
    constants: Vec<(&'static str, Vec<Expr>)>,
}

impl<C: Curves> Builder<'_, '_, C> {
    fn set(&mut self, name: &'static str, value: &Expr) {
        self.fields.push((name, value.clone()));
    }

    /// `symbols(f'c_0:{n}_{tag}_{name}')`, made once per tag.
    fn constants(&mut self, curve: Curve) -> Vec<Expr> {
        let tag = constant_tag(curve);
        if let Some((_, symbols)) = self.constants.iter().find(|(t, _)| *t == tag) {
            return symbols.clone();
        }
        let symbols: Vec<Expr> = (0..curve.nargs() - 1)
            .map(|i| self.o.0.symbol(&format!("c_{i}_{tag}_{}", self.p.name)))
            .collect();
        self.constants.push((tag, symbols.clone()));
        symbols
    }

    fn curve(&mut self, curve: Curve, x: &Expr) -> Result<Expr, C::Error> {
        if self.p.with_defaults {
            self.curves.apply(curve, x, None)
        } else {
            let constants = self.constants(curve);
            self.curves.apply(curve, x, Some(&constants))
        }
    }

    /// `sqrt(d**2 + (l_M_opt*sin(alpha_opt))**2)`.
    fn fiber_length(&self, d: &Expr) -> Expr {
        let o = &self.o;
        let p = self.p;
        let h = o.mul(
            &p.optimal_fiber_length,
            &o.f(Func::Sin, &p.optimal_pennation_angle),
        );
        o.sqrt(&o.add(&o.pow(d, &o.int(2)), &o.pow(&h, &o.int(2))))
    }

    /// The curve constants in SymPy's order (tendon, passive, active,
    /// velocity), empty with defaults.
    fn curve_constants(&self) -> Vec<Expr> {
        if self.p.with_defaults {
            return vec![];
        }
        ["fl_T", "fl_M_pas", "fl_M_act", "fv_M"]
            .iter()
            .flat_map(|tag| {
                self.constants
                    .iter()
                    .find(|(t, _)| t == tag)
                    .map(|(_, symbols)| symbols.clone())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn rigid_tendon(&mut self) -> Result<Parts, C::Error> {
        let p = self.p;
        let (l_mt, v_mt) = (p.length.clone(), p.extension_velocity.clone());
        self.set("_l_MT", &l_mt);
        self.set("_v_MT", &v_mt);
        let l_t = p.tendon_slack_length.clone();
        self.set("_l_T", &l_t);
        let l_t_tilde = self.o.int(1);
        self.set("_l_T_tilde", &l_t_tilde);
        let l_m = self.fiber_length(&self.o.sub(&l_mt, &l_t));
        self.set("_l_M", &l_m);
        let l_m_tilde = self.o.div(&l_m, &p.optimal_fiber_length);
        self.set("_l_M_tilde", &l_m_tilde);
        let o = &self.o;
        let v_m = o.div(&o.mul(&v_mt, &o.sub(&l_mt, &p.tendon_slack_length)), &l_m);
        let v_m_tilde = o.div(&v_m, &p.maximal_fiber_velocity);
        self.set("_v_M", &v_m);
        self.set("_v_M_tilde", &v_m_tilde);
        let fl_t = self.curve(Curve::TendonForceLength, &l_t_tilde)?;
        self.set("_fl_T", &fl_t);
        let fl_m_pas = self.curve(Curve::FiberForceLengthPassive, &l_m_tilde)?;
        self.set("_fl_M_pas", &fl_m_pas);
        let fl_m_act = self.curve(Curve::FiberForceLengthActive, &l_m_tilde)?;
        self.set("_fl_M_act", &fl_m_act);
        let fv_m = self.curve(Curve::FiberForceVelocity, &v_m_tilde)?;
        self.set("_fv_M", &fv_m);
        let o = &self.o;
        // a*fl_M_act*fv_M + fl_M_pas + beta*v_M_tilde
        let f_m_tilde = o.add(
            &o.add(&o.mul(&o.mul(&p.activation, &fl_m_act), &fv_m), &fl_m_pas),
            &o.mul(&p.fiber_damping_coefficient, &v_m_tilde),
        );
        let f_m = o.mul(&f_m_tilde, &p.peak_isometric_force);
        let cos_alpha = o.f(Func::Cos, &p.optimal_pennation_angle);
        let f_t = o.mul(&f_m, &cos_alpha);
        self.set("_F_M_tilde", &f_m_tilde);
        self.set("_F_T_tilde", &f_m_tilde);
        self.set("_F_M", &f_m);
        self.set("_cos_alpha", &cos_alpha);
        self.set("_F_T", &f_t);
        Ok((f_t, vec![], vec![]))
    }

    fn fiber_length_explicit(&mut self, l_m_tilde: &Expr) -> Result<Parts, C::Error> {
        let p = self.p;
        self.set("_l_M_tilde", l_m_tilde);
        let (l_mt, v_mt) = (p.length.clone(), p.extension_velocity.clone());
        self.set("_l_MT", &l_mt);
        self.set("_v_MT", &v_mt);
        let o = &self.o;
        let l_m = o.mul(l_m_tilde, &p.optimal_fiber_length);
        // l_MT - sqrt(l_M**2 - (l_M_opt*sin(alpha_opt))**2)
        let h = o.mul(
            &p.optimal_fiber_length,
            &o.f(Func::Sin, &p.optimal_pennation_angle),
        );
        let l_t = o.sub(
            &l_mt,
            &o.sqrt(&o.sub(&o.pow(&l_m, &o.int(2)), &o.pow(&h, &o.int(2)))),
        );
        let l_t_tilde = o.div(&l_t, &p.tendon_slack_length);
        let cos_alpha = o.div(&o.sub(&l_mt, &l_t), &l_m);
        self.set("_l_M", &l_m);
        self.set("_l_T", &l_t);
        self.set("_l_T_tilde", &l_t_tilde);
        self.set("_cos_alpha", &cos_alpha);
        let fl_t = self.curve(Curve::TendonForceLength, &l_t_tilde)?;
        self.set("_fl_T", &fl_t);
        let fl_m_pas = self.curve(Curve::FiberForceLengthPassive, l_m_tilde)?;
        self.set("_fl_M_pas", &fl_m_pas);
        let fl_m_act = self.curve(Curve::FiberForceLengthActive, l_m_tilde)?;
        self.set("_fl_M_act", &fl_m_act);
        let o = &self.o;
        let f_t = o.mul(&fl_t, &p.peak_isometric_force);
        let f_m = o.div(&f_t, &cos_alpha);
        let f_m_tilde = o.div(&f_m, &p.peak_isometric_force);
        let fv_m = o.div(
            &o.sub(&f_m_tilde, &fl_m_pas),
            &o.mul(&p.activation, &fl_m_act),
        );
        self.set("_F_T_tilde", &fl_t);
        self.set("_F_T", &f_t);
        self.set("_F_M", &f_m);
        self.set("_F_M_tilde", &f_m_tilde);
        self.set("_fv_M", &fv_m);
        let v_m_tilde = self.curve(Curve::FiberForceVelocityInverse, &fv_m)?;
        self.set("_v_M_tilde", &v_m_tilde);
        let o = &self.o;
        let rate = o.mul(
            &o.div(&p.maximal_fiber_velocity, &p.optimal_fiber_length),
            &v_m_tilde,
        );
        self.set("_dl_M_tilde_dt", &rate);
        Ok((f_t, vec![l_m_tilde.clone()], vec![rate]))
    }

    fn tendon_force_explicit(&mut self, f_t_tilde: &Expr, t: &Expr) -> Result<Parts, C::Error> {
        let p = self.p;
        self.set("_F_T_tilde", f_t_tilde);
        let (l_mt, v_mt) = (p.length.clone(), p.extension_velocity.clone());
        self.set("_l_MT", &l_mt);
        self.set("_v_MT", &v_mt);
        self.set("_fl_T", f_t_tilde);
        let l_t_tilde = self.curve(Curve::TendonForceLengthInverse, f_t_tilde)?;
        self.set("_fl_T_inv", &l_t_tilde);
        self.set("_l_T_tilde", &l_t_tilde);
        let l_t = self.o.mul(&l_t_tilde, &p.tendon_slack_length);
        let l_m = self.fiber_length(&self.o.sub(&l_mt, &l_t));
        let l_m_tilde = self.o.div(&l_m, &p.optimal_fiber_length);
        self.set("_l_T", &l_t);
        self.set("_l_M", &l_m);
        self.set("_l_M_tilde", &l_m_tilde);
        let fl_m_pas = self.curve(Curve::FiberForceLengthPassive, &l_m_tilde)?;
        self.set("_fl_M_pas", &fl_m_pas);
        let fl_m_act = self.curve(Curve::FiberForceLengthActive, &l_m_tilde)?;
        self.set("_fl_M_act", &fl_m_act);
        let o = &self.o;
        let cos_alpha = o.div(&o.sub(&l_mt, &l_t), &l_m);
        let f_t = o.mul(f_t_tilde, &p.peak_isometric_force);
        let f_m = o.div(&f_t, &cos_alpha);
        let f_m_tilde = o.div(&f_m, &p.peak_isometric_force);
        let fv_m = o.div(
            &o.sub(&f_m_tilde, &fl_m_pas),
            &o.mul(&p.activation, &fl_m_act),
        );
        self.set("_cos_alpha", &cos_alpha);
        self.set("_F_T", &f_t);
        self.set("_F_M", &f_m);
        self.set("_F_M_tilde", &f_m_tilde);
        self.set("_fv_M", &fv_m);
        let v_m_tilde = self.curve(Curve::FiberForceVelocityInverse, &fv_m)?;
        self.set("_fv_M_inv", &v_m_tilde);
        self.set("_v_M_tilde", &v_m_tilde);
        let o = &self.o;
        let v_m = o.mul(&v_m_tilde, &p.maximal_fiber_velocity);
        let v_t = o.sub(&v_mt, &o.div(&v_m, &cos_alpha));
        let v_t_tilde = o.div(&v_t, &p.tendon_slack_length);
        self.set("_v_M", &v_m);
        self.set("_v_T", &v_t);
        self.set("_v_T_tilde", &v_t_tilde);
        let fl_t = self.curve(Curve::TendonForceLength, &l_t_tilde)?;
        self.set("_fl_T", &fl_t);
        // fl_T.diff(t).subs({l_T_tilde.diff(t): v_T_tilde})
        let c = self.o.0;
        let by_t = [(t.clone(), c.int(1))];
        let rate = c.subs(
            &c.derivative(&fl_t, &by_t, true)?,
            &c.derivative(&l_t_tilde, &by_t, true)?,
            &v_t_tilde,
        )?;
        self.set("_dF_T_tilde_dt", &rate);
        Ok((f_t, vec![f_t_tilde.clone()], vec![rate]))
    }
}

/// The dynamics of `formulation` for the model `p` with the curves
/// `curves`.
pub fn dynamics<C: Curves>(
    c: &Context,
    formulation: &Formulation,
    p: &Parameters<'_>,
    curves: &mut C,
) -> Result<Dynamics, C::Error> {
    let mut b = Builder {
        o: Ops(c),
        p,
        curves,
        fields: vec![],
        constants: vec![],
    };
    let (tendon_force, state_vars, state_eqns) = match formulation {
        Formulation::RigidTendon => b.rigid_tendon()?,
        Formulation::FiberLengthExplicit { fiber_length } => {
            b.fiber_length_explicit(fiber_length)?
        }
        Formulation::TendonForceExplicit { tendon_force, time } => {
            b.tendon_force_explicit(tendon_force, time)?
        }
    };
    let curve_constants = b.curve_constants();
    Ok(Dynamics {
        fields: b.fields,
        tendon_force,
        state_vars,
        state_eqns,
        curve_constants,
    })
}

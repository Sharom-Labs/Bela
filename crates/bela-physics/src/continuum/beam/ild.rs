//! Influence-line diagrams: the reactions, shear and moment as a unit
//! load moves along the beam (at `ild_variable`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::BeamReactions;
use crate::{Expr, Result};

/// What the I.L.D. solves read.
#[derive(Clone, Debug)]
pub struct BeamIldInput {
    pub x: Expr,
    pub length: Expr,
    /// `ild_variable`, the moving load's position.
    pub a: Expr,
    /// The moving load's value.
    pub value: Expr,
    /// `_solve_for_ild_equations(value)`: shear and moment.
    pub shear: Expr,
    pub moment: Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumBeamIldContext {
    /// `Beam._solve_for_ild_equations(value)`: the shear and moment of
    /// the load with a moving point load `value` at `a`.
    fn beam_ild_equations(
        &self,
        load: &Expr,
        x: &Expr,
        a: &Expr,
        value: &Expr,
    ) -> Result<(Expr, Expr)>;
    /// End equations, evaluated before user boundary-curve callbacks.
    fn beam_ild_reaction_ends(&self, s: &BeamIldInput) -> Result<Vec<Expr>>;
    /// One boundary equation. The scheduler supplies the curve after the
    /// corresponding callback, so repeated callbacks need not agree.
    fn beam_ild_reaction_boundary(
        &self,
        s: &BeamIldInput,
        kind: &str,
        curve: &Expr,
        position: &Expr,
        value: &Expr,
    ) -> Result<Expr>;
    /// `Beam.solve_for_ild_reactions(value, *reactions)`.
    #[allow(clippy::too_many_arguments)]
    fn beam_solve_ild_reactions(
        &self,
        s: &BeamIldInput,
        beam_shear: &Expr,
        beam_moment: &Expr,
        bcs: [&[(Expr, Expr)]; 4],
        reactions: &[Expr],
        rotation: &[Expr],
        deflection: &[Expr],
    ) -> Result<BeamReactions>;
    /// The two limit curves before any reaction-map lookup.
    fn beam_ild_curve_parts(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        moment: bool,
    ) -> Result<(Expr, Expr)>;
    /// Recombine the two curves after the ordered reaction substitutions.
    fn beam_ild_curve_result(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        moment: bool,
        c1: &Expr,
        c2: &Expr,
    ) -> Result<Expr>;
    /// `Beam.solve_for_ild_shear(distance, value, *reactions)`, given the
    /// reactions' I.L.D. values in order.
    fn beam_solve_ild_shear(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        reactions: &[(Expr, Expr)],
    ) -> Result<Expr>;
    /// `Beam.solve_for_ild_moment(distance, value, *reactions)`.
    fn beam_solve_ild_moment(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        reactions: &[(Expr, Expr)],
    ) -> Result<Expr>;
}

impl ContinuumBeamIldContext for crate::Context {
    fn beam_ild_equations(
        &self,
        load: &Expr,
        x: &Expr,
        a: &Expr,
        value: &Expr,
    ) -> Result<(Expr, Expr)> {
        let load = self.add([
            load.clone(),
            self.mul([value.clone(), self.beam_sf(x, a, -1)?])?,
        ])?;
        let shear = self.neg(&self.beam_integrate(&load, x)?)?;
        let moment = self.beam_integrate(&shear, x)?;
        Ok((shear, moment))
    }
    fn beam_ild_reaction_ends(&self, s: &BeamIldInput) -> Result<Vec<Expr>> {
        let (x, l, a, value) = (&s.x, &s.length, &s.a, &s.value);
        Ok(vec![
            self.sub(
                &self.limit(&s.shear, x, l, "+")?,
                &self.mul([
                    value.clone(),
                    self.sub(&self.beam_sf(a, &self.zero(), 0)?, &self.beam_sf(a, l, 0)?)?,
                ])?,
            )?,
            self.sub(
                &self.limit(&s.moment, x, l, "+")?,
                &self.mul([value.clone(), self.beam_ild_lever(a, l)?])?,
            )?,
        ])
    }
    fn beam_ild_reaction_boundary(
        &self,
        s: &BeamIldInput,
        kind: &str,
        curve: &Expr,
        position: &Expr,
        value: &Expr,
    ) -> Result<Expr> {
        let e = self.sub(&self.subs(curve, &s.x, position)?, value)?;
        let a = &s.a;
        let zero = self.zero();
        let neg_a = self.neg(a)?;
        match kind {
            "shear_force" => {
                let sinc = self.mul([
                    s.value.clone(),
                    self.sub(
                        &self.beam_sf(&neg_a, &self.neg(position)?, 0)?,
                        &self.beam_sf(&neg_a, &zero, 0)?,
                    )?,
                ])?;
                self.sub(&self.beam_finite_terms(&e)?, &sinc)
            }
            "bending_moment" => self.sub(
                &self.beam_finite_terms(&e)?,
                &self.mul([s.value.clone(), self.beam_ild_lever(a, position)?])?,
            ),
            "slope" | "deflection" => {
                let (n, fact) = if kind == "slope" { (2, 2) } else { (3, 6) };
                let t = self.add([
                    self.beam_sf(&neg_a, &zero, 1)?,
                    self.mul([position.clone(), self.beam_sf(&neg_a, &zero, 0)?])?,
                ])?;
                self.add([
                    e,
                    self.mul([
                        s.value.clone(),
                        self.div(&self.cm_pow_n(&t, n)?, &self.int(fact))?,
                    ])?,
                ])
            }
            _ => Err(crate::Error::InvalidArgument(
                "unknown Beam boundary kind".into(),
            )),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn beam_solve_ild_reactions(
        &self,
        s: &BeamIldInput,
        beam_shear: &Expr,
        beam_moment: &Expr,
        bcs: [&[(Expr, Expr)]; 4],
        reactions: &[Expr],
        rotation: &[Expr],
        deflection: &[Expr],
    ) -> Result<BeamReactions> {
        let [bc_shear, bc_moment, bc_slope, bc_deflection] = bcs;
        let x = &s.x;
        let mut eqs = self.beam_ild_reaction_ends(s)?;
        for (kind, curve, rows) in [
            ("shear_force", beam_shear, bc_shear),
            ("bending_moment", beam_moment, bc_moment),
        ] {
            for (pos, val) in rows {
                eqs.push(self.beam_ild_reaction_boundary(s, kind, curve, pos, val)?);
            }
        }
        let slope_curve = self.add([self.beam_integrate(&s.moment, x)?, self.symbol("C3")])?;
        for (pos, val) in bc_slope {
            eqs.push(self.beam_ild_reaction_boundary(s, "slope", &slope_curve, pos, val)?);
        }
        let deflection_curve =
            self.add([self.beam_integrate(&slope_curve, x)?, self.symbol("C4")])?;
        for (pos, val) in bc_deflection {
            eqs.push(self.beam_ild_reaction_boundary(
                s,
                "deflection",
                &deflection_curve,
                pos,
                val,
            )?);
        }
        self.beam_split_solution(eqs, reactions, rotation, deflection)
    }
    fn beam_ild_curve_parts(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        moment: bool,
    ) -> Result<(Expr, Expr)> {
        let (x, l, a, value) = (&s.x, &s.length, &s.a, &s.value);
        let curve = if moment { &s.moment } else { &s.shear };
        let at_d = self.limit(curve, x, distance, "+")?;
        let force = if moment {
            self.mul([value.clone(), self.beam_ild_lever(a, distance)?])?
        } else {
            value.clone()
        };
        let c1 = self.sub(&force, &at_d)?;
        let at_l = self.limit(curve, x, l, "+")?;
        let at_d = self.limit(curve, x, distance, "+")?;
        let force = if moment {
            self.mul([value.clone(), self.beam_ild_lever(a, l)?])?
        } else {
            value.clone()
        };
        Ok((c1, self.sub(&self.sub(&at_l, &at_d)?, &force)?))
    }
    fn beam_ild_curve_result(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        moment: bool,
        c1: &Expr,
        c2: &Expr,
    ) -> Result<Expr> {
        let a = &s.a;
        let result = self.sub(
            c1,
            &self.mul([self.sub(c1, c2)?, self.beam_sf(a, distance, 0)?])?,
        )?;
        if moment {
            return Ok(result);
        }
        self.add([
            self.sub(
                &result,
                &self.mul([
                    s.value.clone(),
                    self.beam_sf(&self.neg(a)?, &self.zero(), 0)?,
                ])?,
            )?,
            self.mul([s.value.clone(), self.beam_sf(a, &s.length, 0)?])?,
        ])
    }
    fn beam_solve_ild_shear(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        reactions: &[(Expr, Expr)],
    ) -> Result<Expr> {
        let (c1, c2) = self.beam_ild_curve_parts(s, distance, false)?;
        let c1 = self.beam_ild_subs(c1, reactions)?;
        let c2 = self.beam_ild_subs(c2, reactions)?;
        self.beam_ild_curve_result(s, distance, false, &c1, &c2)
    }
    fn beam_solve_ild_moment(
        &self,
        s: &BeamIldInput,
        distance: &Expr,
        reactions: &[(Expr, Expr)],
    ) -> Result<Expr> {
        let (c1, c2) = self.beam_ild_curve_parts(s, distance, true)?;
        let c1 = self.beam_ild_subs(c1, reactions)?;
        let c2 = self.beam_ild_subs(c2, reactions)?;
        self.beam_ild_curve_result(s, distance, true, &c1, &c2)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumBeamIldContextInternal {
    /// `l*<a>^0 - <a>^1 + <a - l>^1` of the moving load at `a`, `l` a
    /// position.
    fn beam_ild_lever(&self, a: &Expr, l: &Expr) -> Result<Expr>;
    /// `c.subs(r, value)` for each reaction in order.
    fn beam_ild_subs(&self, c: Expr, reactions: &[(Expr, Expr)]) -> Result<Expr>;
}

impl ContinuumBeamIldContextInternal for crate::Context {
    fn beam_ild_lever(&self, a: &Expr, l: &Expr) -> Result<Expr> {
        let zero = self.zero();
        self.add([
            self.sub(
                &self.mul([l.clone(), self.beam_sf(a, &zero, 0)?])?,
                &self.beam_sf(a, &zero, 1)?,
            )?,
            self.beam_sf(a, l, 1)?,
        ])
    }
    fn beam_ild_subs(&self, mut c: Expr, reactions: &[(Expr, Expr)]) -> Result<Expr> {
        for (r, v) in reactions {
            c = self.subs(&c, r, v)?;
        }
        Ok(c)
    }
}

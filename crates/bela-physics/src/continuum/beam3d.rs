//! `Beam3D` of `sympy.physics.continuum_mechanics.beam`: the shear forces
//! and bending moments along the three axes and the reaction solve per
//! direction. The bindings keep the beam's state.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::{Error, Expr, Result};

/// A direction's unknown reactions and their values.
pub type Beam3dReactions = (Vec<Expr>, Vec<Expr>);

/// Solve an equation with zero right-hand side and return the solution RHS.
/// Supplied by the `Beam3D` operation owner, not the physics algorithms.
pub type Beam3dSolveRhs = fn(&crate::Context, &Expr, Option<&Expr>) -> Result<Expr>;

/// What `Beam3D.solve_slope_deflection` reads.
#[derive(Clone, Debug)]
pub struct Beam3dSlopeInput {
    pub x: Expr,
    pub length: Expr,
    pub elastic_modulus: Expr,
    pub shear_modulus: Expr,
    /// The second moments about the y and z axes (equal for one value).
    pub iy: Expr,
    pub iz: Expr,
    pub area: Expr,
    pub load: [Expr; 3],
    pub moment: [Expr; 3],
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumBeam3dContext {
    /// `Beam3D.shear_force()`: `integrate(-q, x)` of each axis's load.
    fn beam3d_shear_force(&self, load: &[Expr; 3], x: &Expr) -> Result<[Expr; 3]>;
    /// `Beam3D.bending_moment()` from the moment loads and the shear
    /// forces.
    fn beam3d_bending_moment(
        &self,
        moment_load: &[Expr; 3],
        shear: &[Expr; 3],
        x: &Expr,
    ) -> Result<[Expr; 3]>;
    /// `Beam3D.solve_for_reaction_loads(*reactions)`'s solves: for each
    /// direction whose shear or moment has some of the `reactions`, those
    /// reactions and their values (`None` for the others). An error stops
    /// the directions after it, as SymPy's loop does; the binding checks
    /// each direction's values against the earlier ones in order.
    fn beam3d_solve_reactions(
        &self,
        load: &[Expr; 3],
        x: &Expr,
        length: &Expr,
        reactions: &[Expr],
    ) -> Vec<Result<Option<Beam3dReactions>>>;
    /// `Beam3D`'s maxima along one axis: the zeros of `deriv` inside the
    /// beam, then 0 and `end`; the index of the candidate where `|curve|`
    /// is largest (the first of equal ones), the zeros and that value.
    fn beam3d_max(
        &self,
        curve: &Expr,
        deriv: &Expr,
        x: &Expr,
        length: &Expr,
        end: &Expr,
    ) -> Result<(usize, Vec<Expr>, Expr)>;
    /// `Beam3D.solve_for_torsion()`: the angular deflection from the
    /// torsion moments at `points` (in `_torsion_moment`'s order; at least
    /// one), `stiffness` the shear modulus times the polar moment.
    fn beam3d_angular_deflection(
        &self,
        x: &Expr,
        torsion: &[(Expr, Expr)],
        stiffness: &Expr,
    ) -> Result<Expr>;
    /// `Beam3D.solve_slope_deflection()`: the deflections and slopes in the
    /// order SymPy stores them (`(true, i)` for `_deflection[i]`, `(false,
    /// i)` for `_slope[i]`), up to the first error.
    fn beam3d_slope_deflection(
        &self,
        s: &Beam3dSlopeInput,
        solve_rhs: Beam3dSolveRhs,
    ) -> (Vec<(bool, usize, Expr)>, Option<Error>);
}

impl ContinuumBeam3dContext for crate::Context {
    fn beam3d_shear_force(&self, load: &[Expr; 3], x: &Expr) -> Result<[Expr; 3]> {
        let f = |q: &Expr| self.beam_integrate(&self.neg(q)?, x);
        Ok([f(&load[0])?, f(&load[1])?, f(&load[2])?])
    }
    fn beam3d_bending_moment(
        &self,
        moment_load: &[Expr; 3],
        shear: &[Expr; 3],
        x: &Expr,
    ) -> Result<[Expr; 3]> {
        let m = |i: usize| self.neg(&moment_load[i]);
        Ok([
            self.beam_integrate(&m(0)?, x)?,
            self.beam_integrate(&self.add([m(1)?, shear[2].clone()])?, x)?,
            self.beam_integrate(&self.sub(&m(2)?, &shear[1])?, x)?,
        ])
    }
    fn beam3d_solve_reactions(
        &self,
        load: &[Expr; 3],
        x: &Expr,
        length: &Expr,
        reactions: &[Expr],
    ) -> Vec<Result<Option<Beam3dReactions>>> {
        let integrate = |v: &Expr| self.beam_integrate(v, x);
        let curves = (|| {
            let shear = [
                integrate(&load[0])?,
                integrate(&load[1])?,
                integrate(&load[2])?,
            ];
            let moment = [
                integrate(&shear[0])?,
                integrate(&shear[1])?,
                integrate(&shear[2])?,
            ];
            Ok((shear, moment))
        })();
        let (shear, moment) = match curves {
            Ok(c) => c,
            Err(e) => return vec![Err(e)],
        };
        let mut out = vec![];
        for i in 0..3 {
            let react: Vec<Expr> = reactions
                .iter()
                .filter(|r| {
                    bela_integrals::has(&shear[i], r) || bela_integrals::has(&moment[i], r)
                })
                .cloned()
                .collect();
            if react.is_empty() {
                out.push(Ok(None));
                continue;
            }
            let solved = (|| {
                let eqs = [
                    self.limit(&shear[i], x, length, "+")?,
                    self.limit(&moment[i], x, length, "+")?,
                ];
                self.beam_linsolve(&eqs, &react)?
                    .ok_or_else(|| Error::Index("tuple index out of range".into()))
            })();
            match solved {
                Ok(sol) => out.push(Ok(Some((react, sol)))),
                Err(e) => {
                    out.push(Err(e));
                    break;
                }
            }
        }
        out
    }
    fn beam3d_max(
        &self,
        curve: &Expr,
        deriv: &Expr,
        x: &Expr,
        length: &Expr,
        end: &Expr,
    ) -> Result<(usize, Vec<Expr>, Expr)> {
        let zeros = self.beam_slope_zeros(deriv, x, length)?;
        let mut points = zeros.clone();
        points.extend([self.zero(), end.clone()]);
        let values = points
            .iter()
            .map(|p| self.cm_f(crate::expr::Func::Abs, &self.subs(curve, x, p)?))
            .collect::<Result<Vec<_>>>()?;
        let (k, m) = self.beam_max_index(&values)?;
        Ok((k, zeros, m))
    }
    fn beam3d_angular_deflection(
        &self,
        x: &Expr,
        torsion: &[(Expr, Expr)],
        stiffness: &Expr,
    ) -> Result<Expr> {
        use crate::Compound::{GreaterThan, LessThan};
        let mut sum = self.zero();
        for (_, v) in torsion {
            sum = self.add([sum, v.clone()])?;
        }
        let zero = self.zero();
        let le = |p: &Expr| self.relational(LessThan, x, p);
        let ge = |p: &Expr| self.relational(GreaterThan, x, p);
        // SymPy indexes the first point, an IndexError without one.
        let Some((first, _)) = torsion.first() else {
            return Err(Error::Index("list index out of range".into()));
        };
        let mut diagram =
            self.cm_py_piecewise(vec![(sum.clone(), le(first)?), (zero.clone(), ge(first)?)])?;
        for i in 1..torsion.len() {
            let (prev, p) = (&torsion[i - 1], &torsion[i].0);
            sum = self.sub(&sum, &prev.1)?;
            let piece = self.cm_py_piecewise(vec![
                (zero.clone(), le(&prev.0)?),
                (sum.clone(), le(p)?),
                (zero.clone(), ge(p)?),
            ])?;
            diagram = self.add([diagram, piece])?;
        }
        // integrate(diagram): its one free symbol is the variable.
        let free = self.free_symbols(&diagram);
        if free.len() != 1 {
            return Err(Error::InvalidArgument(format!(
                "specify dummy variables for {diagram}"
            )));
        }
        let var = free.into_iter().next().expect("one symbol");
        let integrated = self.beam_integrate(&diagram, &var)?;
        self.div(&integrated, stiffness)
    }
    fn beam3d_slope_deflection(
        &self,
        s: &Beam3dSlopeInput,
        solve_rhs: Beam3dSolveRhs,
    ) -> (Vec<(bool, usize, Expr)>, Option<Error>) {
        let mut out = vec![];
        let r = self.beam3d_slope_deflection_(s, solve_rhs, &mut out);
        (out, r.err())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumBeam3dContextInternal {
    /// The constants `s1`, `s2` of `sol` from its values 0 at both ends,
    /// substituted (`sol.subs({s1: .., s2: ..})`), and the value of `s2`.
    fn beam3d_fix(
        &self,
        sol: &Expr,
        x: &Expr,
        length: &Expr,
        s1: &Expr,
        s2: &Expr,
    ) -> Result<(Expr, Expr)>;
    fn beam3d_slope_deflection_(
        &self,
        s: &Beam3dSlopeInput,
        solve_rhs: Beam3dSolveRhs,
        out: &mut Vec<(bool, usize, Expr)>,
    ) -> Result<()>;
}

impl ContinuumBeam3dContextInternal for crate::Context {
    fn beam3d_fix(
        &self,
        sol: &Expr,
        x: &Expr,
        length: &Expr,
        s1: &Expr,
        s2: &Expr,
    ) -> Result<(Expr, Expr)> {
        let eqs = [self.subs(sol, x, &self.zero())?, self.subs(sol, x, length)?];
        let c = self
            .beam_linsolve(&eqs, &[s1.clone(), s2.clone()])?
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        let fixed = self.cm_subs_unordered(
            sol,
            &super::beam::dict([(s1.clone(), c[0].clone()), (s2.clone(), c[1].clone())]),
        )?;
        Ok((fixed, c[1].clone()))
    }
    fn beam3d_slope_deflection_(
        &self,
        s: &Beam3dSlopeInput,
        solve_rhs: Beam3dSolveRhs,
        out: &mut Vec<(bool, usize, Expr)>,
    ) -> Result<()> {
        use crate::function::FunctionHead;
        let x = &s.x;
        let defl = self.apply(
            &FunctionHead::undefined("defl", &[])?,
            std::slice::from_ref(x),
        )?;
        let theta = self.apply(
            &FunctionHead::undefined("theta", &[])?,
            std::slice::from_ref(x),
        )?;
        let d = |v: &Expr| self.derivative(v, &[(x.clone(), self.one())], false);
        let (c1, c2, ci) = (self.symbol("C1"), self.symbol("C2"), self.symbol("C_i"));
        let mul = |a: &Expr, b: &Expr| self.mul([a.clone(), b.clone()]);
        let ga = mul(&s.shear_modulus, &s.area)?;
        // Axial deflection: Derivative(E*A*Derivative(defl, x), x) + load_x.
        let eq = self.add([
            d(&mul(&mul(&s.elastic_modulus, &s.area)?, &d(&defl)?)?)?,
            s.load[0].clone(),
        ])?;
        let def_x = solve_rhs(self, &eq, Some(&defl))?;
        let (def_x, _) = self.beam3d_fix(&def_x, x, &s.length, &c1, &c2)?;
        let slope_x = self.derivative(&def_x, &[(x.clone(), self.one())], true)?;
        out.push((true, 0, def_x));
        out.push((false, 0, slope_x));
        // y deflection and z slope.
        let eq1 = self.add([
            self.add([
                d(&mul(&mul(&s.elastic_modulus, &s.iz)?, &d(&theta)?)?)?,
                self.add([self.beam_integrate(&self.neg(&s.load[1])?, x)?, ci.clone()])?,
            ])?,
            s.moment[2].clone(),
        ])?;
        let slope_z = solve_rhs(self, &eq1, None)?;
        let (slope_z, _) = self.beam3d_fix(&slope_z, x, &s.length, &c1, &c2)?;
        let eq2 = self.sub(
            &self.sub(
                &self.add([mul(&ga, &d(&defl)?)?, mul(&s.load[1], x)?])?,
                &ci,
            )?,
            &mul(&ga, &slope_z)?,
        )?;
        let def_y = solve_rhs(self, &eq2, Some(&defl))?;
        let (def_y, ci_y) = self.beam3d_fix(&def_y, x, &s.length, &c1, &ci)?;
        out.push((true, 1, def_y));
        out.push((false, 2, self.subs(&slope_z, &ci, &ci_y)?));
        // z deflection and y slope.
        let eq1 = self.add([
            self.add([
                d(&mul(&mul(&s.elastic_modulus, &s.iy)?, &d(&theta)?)?)?,
                self.sub(&self.beam_integrate(&s.load[2], x)?, &ci)?,
            ])?,
            s.moment[1].clone(),
        ])?;
        let slope_y = solve_rhs(self, &eq1, None)?;
        let (slope_y, _) = self.beam3d_fix(&slope_y, x, &s.length, &c1, &c2)?;
        let eq2 = self.add([
            self.sub(
                &self.add([mul(&ga, &d(&defl)?)?, mul(&s.load[2], x)?])?,
                &ci,
            )?,
            mul(&ga, &slope_y)?,
        ])?;
        let def_z = solve_rhs(self, &eq2, None)?;
        let (def_z, ci_z) = self.beam3d_fix(&def_z, x, &s.length, &c1, &ci)?;
        out.push((true, 2, def_z));
        out.push((false, 1, self.subs(&slope_y, &ci, &ci_z)?));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;

    #[test]
    fn slope_deflection_keeps_axial_result_if_the_next_solve_fails() {
        crate::test_support::install_subsystems();
        bela_integrals::install();
        let c = Context::new();
        let input = Beam3dSlopeInput {
            x: c.symbol("x"),
            length: c.one(),
            elastic_modulus: c.one(),
            shear_modulus: c.one(),
            iy: c.one(),
            iz: c.one(),
            area: c.one(),
            load: std::array::from_fn(|_| c.zero()),
            moment: std::array::from_fn(|_| c.zero()),
        };
        let (curves, error) = c.beam3d_slope_deflection(&input, |c, _, f| {
            let Some(f) = f else {
                return Err(Error::Unsupported("transverse ODE".into()));
            };
            c.add([
                c.mul([c.symbol("C1"), f.args()[0].clone()])?,
                c.symbol("C2"),
            ])
        });
        assert_eq!(curves, [(true, 0, c.zero()), (false, 0, c.zero())]);
        assert!(matches!(error, Some(Error::Unsupported(s)) if s == "transverse ODE"));
    }
}

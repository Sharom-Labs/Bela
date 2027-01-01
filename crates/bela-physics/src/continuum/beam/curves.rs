//! The slope and deflection curves (of one segment or of a beam joined
//! from segments of different second moments), the extreme shear force
//! and bending moment, the points of contraflexure and the maximum
//! deflection.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use super::not_implemented;
use crate::expr::Func;
use crate::order::sympy_args;
use crate::rewrite::Target;
use crate::{Compound, Error, Expr, Node, Result};
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;

/// What the slope and deflection of a beam read.
#[derive(Clone, Debug)]
pub struct BeamCurveInput {
    pub x: Expr,
    pub elastic_modulus: Expr,
    pub second_moment: Expr,
    /// `bending_moment()`, where the curve needs it.
    pub moment: Option<Expr>,
    /// `slope()`, where the deflection needs it.
    pub slope: Option<Expr>,
    /// The segments `(I, end)` of a joined beam's piecewise second moment.
    pub joined: Option<Vec<(Expr, Expr)>>,
    pub bc_slope: Vec<(Expr, Expr)>,
    pub bc_deflection: Vec<(Expr, Expr)>,
    /// `Beam._base_char`, which names the deflection's constants.
    pub base: String,
}

/// `max_shear_force()` / `max_bmoment()`: `(point or Interval, value)`.
pub type BeamMaxCurve = (Expr, Expr);

/// Whether `solve` says with `message` that a curve is zero on a region.
fn zero_on_region(message: &str) -> bool {
    message.contains("An expression is already zero when")
}

fn need(e: &Option<Expr>, what: &str) -> Result<Expr> {
    e.clone()
        .ok_or_else(|| Error::InvalidArgument(format!("the beam's {what} is needed")))
}

#[cfg(test)]
mod callback_tests {
    use super::*;
    use crate::Context;

    #[test]
    fn deflection_keeps_branch_when_callback_changes_boundary_shape() {
        let c = Context::new();
        let input = BeamCurveInput {
            x: c.symbol("x"),
            elastic_modulus: c.int(2),
            second_moment: c.int(3),
            moment: None,
            slope: Some(c.zero()),
            joined: None,
            bc_slope: vec![],
            bc_deflection: vec![(c.zero(), c.one())],
            base: "C".into(),
        };
        // The callback removed slope conditions after the caller selected
        // its slope-input branch. Do not change to the moment-input branch.
        assert_eq!(
            c.beam_deflection_case(&input, false, false).unwrap(),
            c.one()
        );
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumBeamCurvesContext {
    /// `Beam.slope()` with slope boundary conditions (without them it is
    /// the deflection's derivative, [`Context::beam_slope_from`]).
    fn beam_slope(&self, c: &BeamCurveInput) -> Result<Expr>;
    /// `diff(deflection, x)`: the slope of a beam without slope
    /// conditions.
    fn beam_slope_from(&self, deflection: &Expr, x: &Expr) -> Result<Expr>;
    /// `Beam.deflection()`.
    fn beam_deflection(&self, c: &BeamCurveInput) -> Result<Expr>;
    /// Preserve the branch selected before an upstream user curve callback;
    /// boundary values used to fit constants may have changed in that callback.
    fn beam_deflection_case(
        &self,
        c: &BeamCurveInput,
        no_defl: bool,
        no_slope: bool,
    ) -> Result<Expr>;
    /// The singularity points of a shear or moment curve: the second
    /// argument of each term's (last) factor, in order with repeats (the
    /// binding makes a set of them).
    fn beam_singularity_points(&self, curve: &Expr) -> Result<Vec<Expr>>;
    /// `max_shear_force()` / `max_bmoment()`: the extreme absolute value
    /// of `curve` between consecutive singularity `points` (a set's
    /// items, sorted here), from the zeros of `slope` (the load, or the
    /// shear force) or the interval's ends.
    fn beam_max_curve(
        &self,
        curve: &Expr,
        slope: &Expr,
        x: &Expr,
        points: &[Expr],
    ) -> Result<BeamMaxCurve>;
    /// `point_cflexure()`: the zeros of the bending moment without its
    /// terms of negative order, inside the beam.
    fn beam_point_cflexure(&self, moment: &Expr, x: &Expr, length: &Expr) -> Result<Vec<Expr>>;
    /// `max_deflection()`'s candidates: the zeros of the slope inside the
    /// beam.
    fn beam_slope_zeros(&self, slope: &Expr, x: &Expr, length: &Expr) -> Result<Vec<Expr>>;
    /// `max_deflection()` from the slope's zeros: `(point, |deflection|)`
    /// of the largest, or `None`.
    fn beam_max_deflection(
        &self,
        points: &[Expr],
        deflection: &Expr,
        x: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
}

impl ContinuumBeamCurvesContext for crate::Context {
    fn beam_slope(&self, c: &BeamCurveInput) -> Result<Expr> {
        if let Some(segments) = &c.joined {
            return self.beam_joined_curve(c, segments, -1, false);
        }
        let x = &c.x;
        let c3 = self.symbol("C3");
        let moment = need(&c.moment, "bending moment")?;
        let slope_curve = self.add([
            self.neg(&self.beam_integrate(&self.mul([self.beam_flexibility(c)?, moment])?, x)?)?,
            c3.clone(),
        ])?;
        let eqs = self.beam_curve_eqs(&slope_curve, x, &c.bc_slope)?;
        self.beam_fit_constants(&slope_curve, eqs, &[c3])
    }
    fn beam_slope_from(&self, deflection: &Expr, x: &Expr) -> Result<Expr> {
        self.derivative(deflection, &[(x.clone(), self.one())], true)
    }
    fn beam_deflection(&self, c: &BeamCurveInput) -> Result<Expr> {
        self.beam_deflection_case(c, c.bc_deflection.is_empty(), c.bc_slope.is_empty())
    }
    fn beam_deflection_case(
        &self,
        c: &BeamCurveInput,
        no_defl: bool,
        no_slope: bool,
    ) -> Result<Expr> {
        let x = &c.x;
        let c3 = self.symbol(&format!("{}3", c.base));
        let c4 = self.symbol(&format!("{}4", c.base));
        if no_defl && no_slope {
            if let Some(segments) = &c.joined {
                return self.beam_joined_curve(c, segments, -1, true);
            }
            let inner = self.neg(&self.beam_integrate(&need(&c.moment, "bending moment")?, x)?)?;
            return self.add([
                self.add([
                    self.mul([self.beam_flexibility(c)?, self.beam_integrate(&inner, x)?])?,
                    self.mul([c3, x.clone()])?,
                ])?,
                c4,
            ]);
        }
        if no_defl {
            return self.add([self.beam_integrate(&need(&c.slope, "slope")?, x)?, c4]);
        }
        if no_slope {
            if let Some(segments) = &c.joined {
                return self.beam_joined_curve(c, segments, -1, true);
            }
            let slope_curve = self.add([
                self.neg(&self.beam_integrate(&need(&c.moment, "bending moment")?, x)?)?,
                c3.clone(),
            ])?;
            let curve = self.add([self.beam_integrate(&slope_curve, x)?, c4.clone()])?;
            let eqs = self.beam_curve_eqs(&curve, x, &c.bc_deflection)?;
            let curve = self.beam_fit_constants(&curve, eqs, &[c3, c4])?;
            return self.mul([self.beam_flexibility(c)?, curve]);
        }
        if let Some(segments) = &c.joined {
            return self.beam_joined_curve(c, segments, 1, true);
        }
        let c4 = self.symbol("C4");
        let curve = self.add([
            self.beam_integrate(&need(&c.slope, "slope")?, x)?,
            c4.clone(),
        ])?;
        let eqs = self.beam_curve_eqs(&curve, x, &c.bc_deflection)?;
        self.beam_fit_constants(&curve, eqs, &[c4])
    }
    fn beam_singularity_points(&self, curve: &Expr) -> Result<Vec<Expr>> {
        sympy_args(curve)
            .into_iter()
            .map(|term| {
                let term = match term.node() {
                    Node::Mul(_) => sympy_args(&term).pop().expect("a Mul has factors"),
                    _ => term,
                };
                sympy_args(&term)
                    .get(1)
                    .cloned()
                    .ok_or_else(|| Error::Index("tuple index out of range".into()))
            })
            .collect()
    }
    fn beam_max_curve(
        &self,
        curve: &Expr,
        slope: &Expr,
        x: &Expr,
        points: &[Expr],
    ) -> Result<BeamMaxCurve> {
        let order = Self::cm_py_sorted(points.len(), |i, j| self.cm_py_lt(&points[i], &points[j]))?;
        let sing: Vec<Expr> = order.into_iter().map(|i| points[i].clone()).collect();
        let (mut intervals, mut values) = (vec![], vec![]);
        for (i, s) in sing.iter().enumerate() {
            if Self::cm_py_eq(s, &self.zero()) {
                continue;
            }
            let prev = &sing[if i == 0 { sing.len() - 1 } else { i - 1 }];
            let attempt = || -> Result<(Expr, Expr)> {
                let rewritten = self.rewrite(slope, Target::Piecewise)?;
                let window = self.beam_window(x, prev, &rewritten, s)?;
                let mut points = self.beam_solve(&window, x)?;
                let mut val = points
                    .iter()
                    .map(|p| self.beam_abs(&self.subs(curve, x, p)?))
                    .collect::<Result<Vec<_>>>()?;
                points.extend([prev.clone(), s.clone()]);
                val.push(self.beam_abs(&self.limit(curve, x, prev, "+")?)?);
                val.push(self.beam_abs(&self.limit(curve, x, s, "-")?)?);
                let (k, best) = self.beam_max_index(&val)?;
                Ok((points[k].clone(), best))
            };
            match attempt() {
                Ok((at, best)) => {
                    values.push(best);
                    intervals.push(at);
                }
                // The slope is zero on a whole region, so the curve is constant there.
                Err(e) if not_implemented(&e).is_some_and(zero_on_region) => {
                    let initial = self.limit(curve, x, prev, "+")?;
                    let fin = self.limit(curve, x, s, "-")?;
                    let mid_at = self.div(&self.add([prev.clone(), s.clone()])?, &self.int(2))?;
                    let mid = self.subs(curve, x, &mid_at)?;
                    let avg = self.div(&self.add([initial.clone(), fin.clone()])?, &self.int(2))?;
                    if Self::cm_py_eq(&mid, &avg) && !Self::cm_py_eq(&initial, &fin) {
                        values.extend([initial, fin]);
                        intervals.extend([prev.clone(), s.clone()]);
                    } else {
                        values.push(fin);
                        intervals.push(self.interval(prev, s, false, false)?);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        let values = values
            .iter()
            .map(|v| self.beam_abs(v))
            .collect::<Result<Vec<_>>>()?;
        let (k, maximum) = self.beam_max_index(&values)?;
        Ok((intervals[k].clone(), maximum))
    }
    fn beam_point_cflexure(&self, moment: &Expr, x: &Expr, length: &Expr) -> Result<Vec<Expr>> {
        let mut total = self.zero();
        for arg in sympy_args(moment) {
            let order = sympy_args(&arg)
                .get(1)
                .map(sympy_args)
                .and_then(|a| a.get(2).cloned())
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            if !self.cm_py_lt(&order, &self.zero())? {
                total = self.add([total, arg])?;
            }
        }
        let curve = self.beam_window(x, &self.zero(), &total, length)?;
        let rewritten = self.rewrite(&curve, Target::Piecewise)?;
        match self.beam_solve(&rewritten, x) {
            Err(e)
                if not_implemented(&e).is_some_and(zero_on_region) =>
            {
                Err(Error::NotImplemented(
                    "This method cannot be used when a whole region of the bending moment line is equal to 0.".into(),
                ))
            }
            r => r,
        }
    }
    fn beam_slope_zeros(&self, slope: &Expr, x: &Expr, length: &Expr) -> Result<Vec<Expr>> {
        let curve = self.beam_window(x, &self.zero(), slope, length)?;
        self.beam_solve(&self.rewrite(&curve, Target::Piecewise)?, x)
    }
    fn beam_max_deflection(
        &self,
        points: &[Expr],
        deflection: &Expr,
        x: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        if points.is_empty() {
            return Ok(None);
        }
        let defl = points
            .iter()
            .map(|p| self.beam_abs(&self.subs(deflection, x, p)?))
            .collect::<Result<Vec<_>>>()?;
        let (k, m) = self.beam_max_index(&defl)?;
        Ok(Some((points[k].clone(), m)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumBeamCurvesContextInternal {
    /// `abs(e)`.
    fn beam_abs(&self, e: &Expr) -> Result<Expr>;
    /// Python's `max(items)` (`item > best` replaces) and the index of the
    /// first item equal to it (`items.index(best)`).
    fn beam_max_index(&self, items: &[Expr]) -> Result<(usize, Expr)>;
    /// `solve(e, x)` (with SymPy's own flags): the solutions of a single
    /// equation.
    fn beam_solve(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// The slope or deflection of a joined beam, segment by segment.
    fn beam_joined_curve(
        &self,
        c: &BeamCurveInput,
        segments: &[(Expr, Expr)],
        sign: i64,
        deflection: bool,
    ) -> Result<Expr>;
    /// `1/(E*I)`.
    fn beam_flexibility(&self, c: &BeamCurveInput) -> Result<Expr>;
    /// `curve.subs({k: v, ...})` with the constants of `linsolve(eqs,
    /// constants)` (`list(...)[0]`, an `IndexError` when inconsistent).
    fn beam_fit_constants(&self, curve: &Expr, eqs: Vec<Expr>, constants: &[Expr]) -> Result<Expr>;
    fn beam_curve_eqs(&self, curve: &Expr, x: &Expr, bcs: &[(Expr, Expr)]) -> Result<Vec<Expr>>;
}

impl ContinuumBeamCurvesContextInternal for crate::Context {
    fn beam_abs(&self, e: &Expr) -> Result<Expr> {
        self.cm_f(Func::Abs, e)
    }
    fn beam_max_index(&self, items: &[Expr]) -> Result<(usize, Expr)> {
        let Some(mut best) = items.first().cloned() else {
            return Err(Error::InvalidArgument(
                "max() iterable argument is empty".into(),
            ));
        };
        for item in &items[1..] {
            if self.cm_py_compare(Compound::StrictGreaterThan, item, &best)? {
                best = item.clone();
            }
        }
        let i = items
            .iter()
            .position(|v| Self::cm_py_eq(v, &best))
            .expect("the maximum is an item");
        Ok((i, best))
    }
    fn beam_solve(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        match self.solve(
            vec![e.clone()],
            true,
            vec![x.clone()],
            true,
            SolveFlags::default(),
        )? {
            SolveOutput::Exprs(v) => Ok(v),
            _ => Err(Error::Unsupported("solve gave no list of solutions".into())),
        }
    }
    fn beam_joined_curve(
        &self,
        c: &BeamCurveInput,
        segments: &[(Expr, Expr)],
        sign: i64,
        deflection: bool,
    ) -> Result<Expr> {
        let x = &c.x;
        let moment = need(&c.moment, "bending moment")?;
        let zero = self.zero();
        let (mut prev_slope, mut prev_def, mut prev_end) =
            (zero.clone(), zero.clone(), zero.clone());
        let mut total = zero;
        let factor = if sign < 0 {
            self.neg(&self.one())?
        } else {
            self.one()
        };
        for (i, (inertia, end)) in segments.iter().enumerate() {
            if i != 0 {
                prev_end = segments[i - 1].1.clone();
            }
            let slope_value = self.mul([
                self.div(&factor, &c.elastic_modulus)?,
                self.beam_integrate_from(&self.div(&moment, inertia)?, x, &prev_end)?,
            ])?;
            let (value, prev) = if deflection {
                let recent = self.add([prev_slope.clone(), slope_value.clone()])?;
                let dv = self.beam_integrate_from(&recent, x, &prev_end)?;
                (dv.clone(), self.add([prev_def.clone(), dv])?)
            } else {
                (
                    slope_value.clone(),
                    self.add([prev_slope.clone(), slope_value.clone()])?,
                )
            };
            let start_term = self.mul([prev.clone(), self.beam_sf(x, &prev_end, 0)?])?;
            total = if i != segments.len() - 1 {
                self.sub(
                    &self.add([total, start_term])?,
                    &self.mul([prev, self.beam_sf(x, end, 0)?])?,
                )?
            } else {
                self.add([total, start_term])?
            };
            prev_slope = self.subs(&slope_value, x, end)?;
            if deflection {
                prev_def = self.subs(&value, x, end)?;
            }
        }
        Ok(total)
    }
    fn beam_flexibility(&self, c: &BeamCurveInput) -> Result<Expr> {
        self.div(
            &self.one(),
            &self.mul([c.elastic_modulus.clone(), c.second_moment.clone()])?,
        )
    }
    fn beam_fit_constants(&self, curve: &Expr, eqs: Vec<Expr>, constants: &[Expr]) -> Result<Expr> {
        let Some(values) = self.beam_linsolve(&eqs, constants)? else {
            return Err(Error::Index("list index out of range".into()));
        };
        let pairs: Vec<_> = constants.iter().cloned().zip(values).collect();
        self.cm_subs_unordered(curve, &super::dict(pairs))
    }
    fn beam_curve_eqs(&self, curve: &Expr, x: &Expr, bcs: &[(Expr, Expr)]) -> Result<Vec<Expr>> {
        bcs.iter()
            .map(|(pos, val)| self.sub(&self.subs(curve, x, pos)?, val))
            .collect()
    }
}

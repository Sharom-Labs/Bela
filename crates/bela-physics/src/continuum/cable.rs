//! `Cable.solve` of `sympy.physics.continuum_mechanics.cable`: the
//! tensions and support reactions of a cable under point loads (method of
//! moments about the supports) or a uniformly distributed load (the
//! parabola through the supports and the lowest point). The bindings keep
//! the cable's state and write the results back.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use crate::expr::Func;
use crate::{Error, Expr, Result};

/// A point load, from `Cable._loads_position` and
/// `Cable._loads['point_load']` (in their order).
#[derive(Clone, Debug)]
pub struct CablePointLoad {
    pub label: String,
    pub x: Expr,
    pub y: Expr,
    pub magnitude: Expr,
    /// Degrees.
    pub direction: Expr,
}

/// A support: its position and the names its reactions and tensions use.
#[derive(Clone, Debug)]
pub struct CableSupport {
    pub x: Expr,
    pub y: Expr,
    /// The label (`R_<label>_x`).
    pub label: String,
    /// `label[0]`, which SymPy's tension names use.
    pub initial: String,
}

/// The point-load solve's results, stored by the binding in this order.
#[derive(Clone, Debug)]
pub struct CablePointSolution {
    pub length: Expr,
    /// `Cable._tension` items in insertion order.
    pub tensions: Vec<(Expr, Expr)>,
    pub tension_func: Expr,
    /// `(R_<left>_x, R_<left>_y, R_<right>_x, R_<right>_y)` with their
    /// symbols, in that order.
    pub reactions: Vec<(Expr, Expr)>,
}

/// The distributed-load solve's results. `reactions` is an error when
/// `tension_at` rejects the left support (the rest is stored first).
#[derive(Debug)]
pub struct CableDistributedSolution {
    pub lowest_y: Expr,
    pub tension: Expr,
    pub reactions: Result<Vec<(Expr, Expr)>>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumCableContext {
    /// The order in which `Cable.solve` takes the point loads: Python's
    /// `sorted` by their `x` (an undecided comparison raises).
    fn cable_load_order(&self, loads: &[CablePointLoad]) -> Result<Vec<usize>>;
    /// `Cable.solve()` with point loads, given in solving order (see
    /// [`Context::cable_load_order`]); at least one.
    fn cable_solve_point_loads(
        &self,
        left: &CableSupport,
        right: &CableSupport,
        loads: &[CablePointLoad],
    ) -> Result<CablePointSolution>;
    /// `Cable.solve(lowest_x)` with the distributed load `applied` (the
    /// first value of `Cable._loads['distributed']`).
    fn cable_solve_distributed(
        &self,
        left: &CableSupport,
        right: &CableSupport,
        lowest_x: &Expr,
        applied: &Expr,
    ) -> Result<CableDistributedSolution>;
}

impl ContinuumCableContext for crate::Context {
    fn cable_load_order(&self, loads: &[CablePointLoad]) -> Result<Vec<usize>> {
        Self::cm_py_sorted(loads.len(), |i, j| self.cm_py_lt(&loads[i].x, &loads[j].x))
    }
    fn cable_solve_point_loads(
        &self,
        left: &CableSupport,
        right: &CableSupport,
        loads: &[CablePointLoad],
    ) -> Result<CablePointSolution> {
        if loads.is_empty() {
            return Err(Error::InvalidArgument("no point loads".into()));
        }
        let zero = self.zero();
        let (mut msl, mut msr) = (zero.clone(), zero.clone());
        let (mut fx, mut fy) = (zero.clone(), zero.clone());
        let mut length = zero;
        let mut tensions = vec![];
        let mut tension_func = vec![];
        let x = self.symbol("x");
        let last = loads.len() - 1;
        for (k, load) in loads.iter().enumerate() {
            let pos = (&load.x, &load.y);
            let prev = if k == 0 {
                (&left.x, &left.y)
            } else {
                (&loads[k - 1].x, &loads[k - 1].y)
            };
            length = self.add([length, self.cable_dist(prev, pos)?])?;
            if k == last {
                length = self.add([length, self.cable_dist((&right.x, &right.y), pos)?])?;
            }
            msl = self.add([msl, self.cable_moment(load, left)?])?;
            fx = self.add([
                fx,
                self.mul([
                    load.magnitude.clone(),
                    self.cm_trig_deg(Func::Cos, &load.direction)?,
                ])?,
            ])?;
            fy = self.add([
                fy,
                self.mul([
                    load.magnitude.clone(),
                    self.cm_trig_deg(Func::Sin, &load.direction)?,
                ])?,
            ])?;
            let next_name = if k == last {
                right.initial.clone()
            } else {
                loads[k + 1].label.clone()
            };
            let label = self.symbol(&format!("{}_{next_name}", load.label));
            let (x1, y1) = if k == last {
                (&right.x, &right.y)
            } else {
                (&loads[k + 1].x, &loads[k + 1].y)
            };
            let slope = self.div(&self.sub(y1, &load.y)?, &self.sub(x1, &load.x)?)?;
            let angle = self.cm_f(Func::Atan, &slope)?;
            let denom = self.cable_lever(left, &load.x, &load.y, &angle)?;
            let t = self.div(&self.neg(&msl)?, &denom)?;
            tensions.push((label, t.clone()));
            tension_func.push((t, self.relational(crate::Compound::LessThan, &x, x1)?));
            msr = self.add([msr, self.cable_moment(load, right)?])?;
        }
        let first = &loads[0];
        let label = self.symbol(&format!("{}_{}", left.initial, first.label));
        let slope = self.div(&self.sub(&first.y, &left.y)?, &self.sub(&first.x, &left.x)?)?;
        let angle = self.neg(&self.cm_f(Func::Atan, &slope)?)?;
        let denom = self.cable_lever(right, &first.x, &first.y, &angle)?;
        let t = self.div(&self.neg(&msr)?, &denom)?;
        tensions.push((label, t.clone()));
        tension_func.insert(
            0,
            (
                t.clone(),
                self.relational(crate::Compound::LessThan, &x, &first.x)?,
            ),
        );
        let tension_func = self.cm_py_piecewise(tension_func)?;
        let half_pi = self.div(&self.special(crate::expr::Special::Pi), &self.int(2))?;
        let angle = self.sub(&half_pi, &angle)?;
        let rx = self.mul([self.neg(&self.cm_f(Func::Sin, &angle)?)?, t.clone()])?;
        let ry = self.mul([self.cm_f(Func::Cos, &angle)?, t])?;
        fx = self.add([fx, rx.clone()])?;
        fy = self.add([fy, ry.clone()])?;
        let r = |label: &str, axis: &str| self.symbol(&format!("R_{label}_{axis}"));
        Ok(CablePointSolution {
            length,
            tensions,
            tension_func,
            reactions: vec![
                (r(&left.label, "x"), rx),
                (r(&left.label, "y"), ry),
                (r(&right.label, "x"), self.neg(&fx)?),
                (r(&right.label, "y"), self.neg(&fy)?),
            ],
        })
    }
    fn cable_solve_distributed(
        &self,
        left: &CableSupport,
        right: &CableSupport,
        lowest_x: &Expr,
        applied: &Expr,
    ) -> Result<CableDistributedSolution> {
        use crate::assume::Fact;
        let a = self.symbol_with("a", &[(Fact::Positive, true)])?;
        let c = self.symbol("c");
        // linsolve(Matrix([[(x - lowest_x)**2, 1, y], ...]), (a, c))
        let mut eqs = vec![];
        for s in [left, right] {
            let row = [self.cm_pow_n(&self.sub(&s.x, lowest_x)?, 2)?, self.one()];
            let mut terms = vec![];
            for (elem, sym) in row.iter().zip([&a, &c]) {
                if Self::cm_py_truthy(elem) {
                    terms.push(self.mul([elem.clone(), sym.clone()])?);
                }
            }
            terms.push(self.neg(&s.y)?);
            eqs.push(self.add(terms)?);
        }
        let sol = self.linsolve_eqs(&eqs, &[a, c])?;
        let Some(sol) = sol.filter(|s| !Self::cm_py_eq(&s[0], &self.zero())) else {
            return Err(Error::InvalidArgument(
                "The lowest point is inconsistent with the supports".into(),
            ));
        };
        let (s0, s1) = (&sol[0], &sol[1]);
        let big_c = self.add([
            s1.clone(),
            self.mul([s0.clone(), self.cm_pow_n(lowest_x, 2)?])?,
        ])?;
        let big_b = self.mul([self.mul([self.int(-2), s0.clone()])?, lowest_x.clone()])?;
        let lowest_y = s1.clone();
        let xs = self.symbol("X");
        let shifted = self.add([xs.clone(), lowest_x.clone()])?;
        let y = self.sub(
            &self.add([
                self.add([
                    self.mul([s0.clone(), self.cm_pow_n(&shifted, 2)?])?,
                    self.mul([big_b, shifted])?,
                ])?,
                big_c,
            ])?,
            &lowest_y,
        )?;
        let h = self.div(
            &self.mul([
                applied.clone(),
                self.cm_pow_n(&self.sub(&right.x, lowest_x)?, 2)?,
            ])?,
            &self.mul([self.int(2), self.sub(&right.y, &lowest_y)?])?,
        )?;
        let slope = self.derivative(&y, &[(xs.clone(), self.one())], true)?;
        let tension = self.div(&h, &self.cm_f(Func::Cos, &self.cm_f(Func::Atan, &slope)?)?)?;
        let reactions = (|| {
            // self.tension_at(left_x)
            let lx = &left.x;
            if self.cm_py_compare(crate::Compound::StrictGreaterThan, lx, &right.x)?
                || self.cm_py_lt(lx, lx)?
            {
                return Err(Error::InvalidArgument(
                    "The value of x should be between the two supports".into(),
                ));
            }
            let t_left =
                self.cm_subs_unordered(&tension, &[(xs.clone(), self.sub(lx, lowest_x)?)])?;
            let mut out = vec![];
            for s in [left, right] {
                let at = self.subs(&slope, &xs, &self.sub(&s.x, lowest_x)?)?;
                let ang = self.cm_f(Func::Atan, &at)?;
                let r = |axis: &str| self.symbol(&format!("R_{}_{axis}", s.label));
                out.push((
                    r("x"),
                    self.mul([t_left.clone(), self.cm_f(Func::Cos, &ang)?])?,
                ));
                out.push((
                    r("y"),
                    self.mul([t_left.clone(), self.cm_f(Func::Sin, &ang)?])?,
                ));
            }
            Ok(out)
        })();
        Ok(CableDistributedSolution {
            lowest_y,
            tension,
            reactions,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumCableContextInternal {
    fn cable_dist(&self, a: (&Expr, &Expr), b: (&Expr, &Expr)) -> Result<Expr>;
    /// The moment of a load at `(x, y)` about a support.
    fn cable_moment(&self, l: &CablePointLoad, s: &CableSupport) -> Result<Expr>;
    /// `|s.y - y2|*cos(angle) + |s.x - x2|*sin(angle)`.
    fn cable_lever(&self, s: &CableSupport, x2: &Expr, y2: &Expr, angle: &Expr) -> Result<Expr>;
}

impl ContinuumCableContextInternal for crate::Context {
    fn cable_dist(&self, a: (&Expr, &Expr), b: (&Expr, &Expr)) -> Result<Expr> {
        let dx = self.cm_pow_n(&self.sub(a.0, b.0)?, 2)?;
        let dy = self.cm_pow_n(&self.sub(a.1, b.1)?, 2)?;
        self.sqrt(&self.add([dx, dy])?)
    }
    fn cable_moment(&self, l: &CablePointLoad, s: &CableSupport) -> Result<Expr> {
        let a = self.mul([
            self.mul([
                l.magnitude.clone(),
                self.cm_trig_deg(Func::Cos, &l.direction)?,
            ])?,
            self.cm_f(Func::Abs, &self.sub(&s.y, &l.y)?)?,
        ])?;
        let b = self.mul([
            self.mul([
                l.magnitude.clone(),
                self.cm_trig_deg(Func::Sin, &l.direction)?,
            ])?,
            self.cm_f(Func::Abs, &self.sub(&s.x, &l.x)?)?,
        ])?;
        self.add([a, b])
    }
    fn cable_lever(&self, s: &CableSupport, x2: &Expr, y2: &Expr, angle: &Expr) -> Result<Expr> {
        self.add([
            self.mul([
                self.cm_f(Func::Abs, &self.sub(&s.y, y2)?)?,
                self.cm_f(Func::Cos, angle)?,
            ])?,
            self.mul([
                self.cm_f(Func::Abs, &self.sub(&s.x, x2)?)?,
                self.cm_f(Func::Sin, angle)?,
            ])?,
        ])
    }
}

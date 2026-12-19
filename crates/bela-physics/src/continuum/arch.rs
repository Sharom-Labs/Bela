//! `Arch.solve` of `sympy.physics.continuum_mechanics.arch`: the
//! cumulative load and moment functions over the load points, the
//! equilibrium equations of the supports (hinges or rollers, with a tie
//! member) and, from the reactions, the bending moment, axial and shear
//! force. The bindings keep the arch's state (its dicts and sets) and
//! write the results back.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use crate::expr::Func;
use crate::{Compound, Error, Expr, Result};
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;

/// A load point of `Arch._points_disc_x` with `(_load_x, _moment_x)` at
/// it, or of `_points_disc_y` with `(_load_y, _moment_y)`.
#[derive(Clone, Debug)]
pub struct ArchPoint {
    pub at: Expr,
    pub load: Expr,
    pub moment: Expr,
}

/// What `Arch.solve` reads from the arch.
#[derive(Clone, Debug)]
pub struct ArchState {
    pub left: (Expr, Expr),
    pub right: (Expr, Expr),
    pub crown: (Expr, Expr),
    /// The points in their sets' iteration order (sorted here, as
    /// `sorted(...)`).
    pub points_x: Vec<ArchPoint>,
    pub points_y: Vec<ArchPoint>,
    pub left_roller: bool,
    pub right_roller: bool,
    /// The tie member's height (`_member[2]`), if one was added.
    pub member: Option<Expr>,
}

/// The equations' solution as `solve` returned it.
#[derive(Clone, Debug)]
pub enum ArchReactions {
    /// A dict of the unknowns' values.
    Dict(Vec<(Expr, Expr)>),
    /// A list (no or several solutions), or a tuple (`Tuple`).
    List,
    Tuple,
}

/// `Arch.solve()`'s first part: the stored functions, then the outcome.
#[derive(Debug)]
pub struct ArchSolve {
    /// `_moment_x_func`, `_moment_y_func`, `_load_x_func`, `_load_y_func`.
    pub funcs: [Expr; 4],
    /// `None` when a roller support has no member (SymPy prints a
    /// message and stops).
    pub reactions: Option<Result<ArchReactions>>,
}

/// The forces along the arch from its reactions.
#[derive(Clone, Debug)]
pub struct ArchForces {
    pub bending_moment: Expr,
    pub axial_force: Expr,
    pub shear_force: Expr,
}

const NO_SOLUTION: &str =
    "cannot access local variable 'solution' where it is not associated with a value";

/// The moments and net loads the equilibrium equations use.
pub(crate) struct ArchMoments {
    moment_a: Expr,
    hinge_left: Expr,
    hinge_right: Expr,
    net_x: Expr,
    net_y: Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ContinuumArchContext {
    /// `Arch.solve()` up to the reactions: the load and moment functions
    /// and `solve` of the equilibrium equations.
    fn arch_solve(&self, s: &ArchState) -> Result<ArchSolve>;
    /// `Arch.solve()`'s forces from the reactions `R_A_x` and `R_A_y`.
    fn arch_forces(
        &self,
        funcs: &[Expr; 4],
        shape: &Expr,
        left: &(Expr, Expr),
        rax: &Expr,
        ray: &Expr,
    ) -> Result<ArchForces>;
}

impl ContinuumArchContext for crate::Context {
    fn arch_solve(&self, s: &ArchState) -> Result<ArchSolve> {
        let (xs, ys, x0) = (self.symbol("x"), self.symbol("y"), self.symbol("x0"));
        let (lxf, mxf) = self.arch_cumulative(&s.points_x, &xs)?;
        let (lyf, myf) = self.arch_cumulative(&s.points_y, &xs)?;
        let funcs = [mxf.clone(), myf.clone(), lxf.clone(), lyf.clone()];
        let ((l0, l1), (r0, _), (cx, cy)) = (&s.left, &s.right, &s.crown);
        let moment_a = self.add([
            self.arch_s2(&myf, &xs, r0, &x0, l0)?,
            self.arch_s2(&mxf, &xs, r0, &ys, l1)?,
        ])?;
        let moment_hinge_left = self.add([
            self.arch_s2(&myf, &xs, cx, &x0, cx)?,
            self.arch_s2(&mxf, &xs, cx, &ys, cy)?,
        ])?;
        let moment_hinge_right = self.sub(
            &self.add([
                self.sub(
                    &self.arch_s2(&myf, &xs, r0, &x0, cx)?,
                    &self.arch_s2(&myf, &xs, cx, &x0, cx)?,
                )?,
                self.arch_s2(&mxf, &xs, r0, &ys, cy)?,
            ])?,
            &self.arch_s2(&mxf, &xs, cx, &ys, cy)?,
        )?;
        let net_x = self.subs(&lxf, &xs, r0)?;
        let net_y = self.subs(&lyf, &xs, r0)?;
        if (s.left_roller || s.right_roller) && s.member.is_none() {
            return Ok(ArchSolve {
                funcs,
                reactions: None,
            });
        }
        let reactions = self.arch_reactions(
            s,
            &ArchMoments {
                moment_a,
                hinge_left: moment_hinge_left,
                hinge_right: moment_hinge_right,
                net_x,
                net_y,
            },
        );
        Ok(ArchSolve {
            funcs,
            reactions: Some(reactions),
        })
    }
    fn arch_forces(
        &self,
        funcs: &[Expr; 4],
        shape: &Expr,
        left: &(Expr, Expr),
        rax: &Expr,
        ray: &Expr,
    ) -> Result<ArchForces> {
        let [mxf, myf, lxf, lyf] = funcs;
        let (xs, x0) = (self.symbol("x"), self.symbol("x0"));
        let height = self.cm_subs_unordered(shape, &[(xs.clone(), x0.clone())])?;
        let bending = self.neg(&self.add([
            self.sub(
                &self.add([self.subs(mxf, &xs, &x0)?, self.subs(myf, &xs, &x0)?])?,
                &self.mul([ray.clone(), self.sub(&x0, &left.0)?])?,
            )?,
            self.mul([rax.clone(), self.sub(&height, &left.1)?])?,
        ])?)?;
        let slope = self.derivative(shape, &[(xs.clone(), self.one())], true)?;
        let angle = self.cm_f(Func::Atan, &slope)?;
        let fx = self.add([lxf.clone(), rax.clone()])?;
        let fy = self.add([lyf.clone(), ray.clone()])?;
        let (cos, sin) = (self.cm_f(Func::Cos, &angle)?, self.cm_f(Func::Sin, &angle)?);
        Ok(ArchForces {
            bending_moment: bending,
            axial_force: self.add([
                self.mul([fx.clone(), cos.clone()])?,
                self.mul([fy.clone(), sin.clone()])?,
            ])?,
            shear_force: self.add([self.mul([self.neg(&fx)?, sin])?, self.mul([fy, cos])?])?,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumArchContextInternal {
    /// The cumulative `(load, moment)` Piecewise functions over sorted
    /// points: `Piecewise((total, x >= point), (previous, True))`.
    fn arch_cumulative(&self, points: &[ArchPoint], x: &Expr) -> Result<(Expr, Expr)>;
    /// `e.subs(a, av).subs(b, bv)`.
    fn arch_s2(&self, e: &Expr, a: &Expr, av: &Expr, b: &Expr, bv: &Expr) -> Result<Expr>;
    fn arch_reactions(&self, s: &ArchState, m: &ArchMoments) -> Result<ArchReactions>;
}

impl ContinuumArchContextInternal for crate::Context {
    fn arch_cumulative(&self, points: &[ArchPoint], x: &Expr) -> Result<(Expr, Expr)> {
        let order = Self::cm_py_sorted(points.len(), |i, j| {
            self.cm_py_lt(&points[i].at, &points[j].at)
        })?;
        let t = self.boolean(true);
        let zero_pw = self.cm_py_piecewise(vec![(self.zero(), t.clone())])?;
        let (mut load_f, mut moment_f) = (zero_pw.clone(), zero_pw);
        let (mut load, mut moment) = (self.zero(), self.zero());
        for i in order {
            let p = &points[i];
            let cond = self.relational(Compound::GreaterThan, x, &p.at)?;
            load = self.add([load, p.load.clone()])?;
            moment = self.add([moment, p.moment.clone()])?;
            load_f =
                self.cm_py_piecewise(vec![(load.clone(), cond.clone()), (load_f, t.clone())])?;
            moment_f = self.cm_py_piecewise(vec![(moment.clone(), cond), (moment_f, t.clone())])?;
        }
        Ok((load_f, moment_f))
    }
    fn arch_s2(&self, e: &Expr, a: &Expr, av: &Expr, b: &Expr, bv: &Expr) -> Result<Expr> {
        self.subs(&self.subs(e, a, av)?, b, bv)
    }
    fn arch_reactions(&self, s: &ArchState, m: &ArchMoments) -> Result<ArchReactions> {
        let ((l0, l1), (r0, r1), (cx, cy)) = (&s.left, &s.right, &s.crown);
        let [rax, ray, rbx, rby, tt] =
            ["R_A_x", "R_A_y", "R_B_x", "R_B_y", "T"].map(|n| self.symbol(n));
        let span = self.sub(r0, l0)?;
        let rise = self.sub(r1, l1)?;
        let ge = |a: &Expr, b: &Expr| self.cm_py_compare(Compound::GreaterThan, a, b);
        // max(l1, r1)
        let maxlr = if self.cm_py_compare(Compound::StrictGreaterThan, r1, l1)? {
            r1.clone()
        } else {
            l1.clone()
        };
        let vertical = self.add([self.add([ray.clone(), rby.clone()])?, m.net_y.clone()])?;
        let eq = |lhs: Expr| self.relational(Compound::Equality, &lhs, &self.zero());
        let mul = |a: &Expr, b: Expr| self.mul([a.clone(), b]);
        let add = |a: Expr, b: Expr| self.add([a, b]);
        let sub = |a: Expr, b: Expr| self.sub(&a, &b);
        let (net_x, moment_a) = (&m.net_x, &m.moment_a);
        let no_solution = || Err(Error::UnboundLocal(NO_SOLUTION.into()));
        let mut syms = vec![
            rax.clone(),
            ray.clone(),
            rbx.clone(),
            rby.clone(),
            tt.clone(),
        ];
        // rby*span - rbx*rise + moment_a
        let span_moment = || {
            add(
                sub(mul(&rby, span.clone())?, mul(&rbx, rise.clone())?)?,
                moment_a.clone(),
            )
        };
        let eqs = if s.left_roller && s.right_roller {
            let m2 = s.member.as_ref().expect("member");
            if ge(m2, &maxlr)? {
                if !Self::cm_py_eq(net_x, &self.zero()) {
                    return Err(Error::InvalidArgument(
                        "net force in x direction not possible under the specified conditions"
                            .into(),
                    ));
                }
                vec![
                    eq(rax.clone())?,
                    eq(rbx.clone())?,
                    eq(vertical.clone())?,
                    eq(span_moment()?)?,
                    eq(add(
                        add(m.hinge_right.clone(), mul(&rby, self.sub(r0, cx)?)?)?,
                        mul(&tt, self.sub(m2, cy)?)?,
                    )?)?,
                ]
            } else if ge(m2, l1)? {
                vec![
                    eq(rax.clone())?,
                    eq(rbx.clone())?,
                    eq(vertical.clone())?,
                    eq(add(
                        sub(mul(&rby, span.clone())?, mul(&tt, self.sub(m2, l1)?)?)?,
                        moment_a.clone(),
                    )?)?,
                    eq(add(tt.clone(), net_x.clone())?)?,
                ]
            } else if ge(m2, r1)? {
                vec![
                    eq(rax.clone())?,
                    eq(rbx.clone())?,
                    eq(vertical.clone())?,
                    eq(add(
                        add(mul(&rby, span.clone())?, mul(&tt, self.sub(m2, l1)?)?)?,
                        moment_a.clone(),
                    )?)?,
                    eq(sub(tt.clone(), net_x.clone())?)?,
                ]
            } else {
                return no_solution();
            }
        } else if s.left_roller {
            let m2 = s.member.as_ref().expect("member");
            let hinge_left = |t: bool| -> Result<Expr> {
                let e = add(m.hinge_left.clone(), mul(&ray, self.sub(l0, cx)?)?)?;
                if t {
                    sub(e, mul(&tt, self.sub(m2, cy)?)?)
                } else {
                    Ok(e)
                }
            };
            if ge(m2, &maxlr)? {
                vec![
                    eq(rax.clone())?,
                    eq(add(rbx.clone(), net_x.clone())?)?,
                    eq(vertical.clone())?,
                    eq(span_moment()?)?,
                    eq(hinge_left(true)?)?,
                ]
            } else if ge(m2, l1)? {
                vec![
                    eq(rax.clone())?,
                    eq(add(add(rbx.clone(), tt.clone())?, net_x.clone())?)?,
                    eq(vertical.clone())?,
                    eq(add(
                        sub(
                            sub(mul(&rby, span.clone())?, mul(&rbx, rise.clone())?)?,
                            mul(&tt, self.sub(m2, l0)?)?,
                        )?,
                        moment_a.clone(),
                    )?)?,
                    eq(hinge_left(true)?)?,
                ]
            } else if ge(m2, r0)? {
                vec![
                    eq(rax.clone())?,
                    eq(add(sub(rbx.clone(), tt.clone())?, net_x.clone())?)?,
                    eq(vertical.clone())?,
                    eq(hinge_left(false)?)?,
                    eq(add(
                        sub(
                            add(moment_a.clone(), mul(&rby, span.clone())?)?,
                            mul(&rbx, rise.clone())?,
                        )?,
                        mul(&tt, self.sub(m2, l1)?)?,
                    )?)?,
                ]
            } else {
                return no_solution();
            }
        } else if s.right_roller {
            let m2 = s.member.as_ref().expect("member");
            let hinge_right = |t: bool| -> Result<Expr> {
                let e = add(m.hinge_right.clone(), mul(&rby, self.sub(r0, cx)?)?)?;
                if t {
                    add(e, mul(&tt, self.sub(m2, cy)?)?)
                } else {
                    Ok(e)
                }
            };
            if ge(m2, &maxlr)? {
                vec![
                    eq(rbx.clone())?,
                    eq(add(rax.clone(), net_x.clone())?)?,
                    eq(vertical.clone())?,
                    eq(hinge_right(true)?)?,
                    eq(add(moment_a.clone(), mul(&rby, span.clone())?)?)?,
                ]
            } else if ge(m2, l1)? {
                vec![
                    eq(rbx.clone())?,
                    eq(add(add(rax.clone(), tt.clone())?, net_x.clone())?)?,
                    eq(vertical.clone())?,
                    eq(hinge_right(false)?)?,
                    eq(add(
                        sub(moment_a.clone(), mul(&tt, self.sub(m2, l1)?)?)?,
                        mul(&rby, span.clone())?,
                    )?)?,
                ]
            } else if ge(m2, r1)? {
                eq(rbx.clone())?;
                eq(add(sub(rax.clone(), tt.clone())?, net_x.clone())?)?;
                eq(vertical.clone())?;
                eq(hinge_right(true)?)?;
                // SymPy's `Eq` with one argument here raises.
                add(
                    add(moment_a.clone(), mul(&tt, self.sub(m2, l1)?)?)?,
                    mul(&rby, span.clone())?,
                )?;
                return Err(Error::Type(
                    "equality_new() missing 1 required positional argument: 'rhs'".into(),
                ));
            } else {
                return no_solution();
            }
        } else {
            syms.truncate(4);
            vec![
                eq(add(add(rax.clone(), rbx.clone())?, net_x.clone())?)?,
                eq(vertical.clone())?,
                eq(span_moment()?)?,
                eq(sub(
                    add(m.hinge_right.clone(), mul(&rby, self.sub(r0, cx)?)?)?,
                    mul(&rbx, self.sub(r1, cy)?)?,
                )?)?,
            ]
        };
        Ok(
            match self.solve(eqs, false, syms, true, SolveFlags::default())? {
                SolveOutput::Dict(d) => ArchReactions::Dict(d.into_iter().collect()),
                SolveOutput::Set(..) => ArchReactions::Tuple,
                _ => ArchReactions::List,
            },
        )
    }
}

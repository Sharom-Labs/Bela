//! `_invert_trig_hyp_real` and `_invert_trig_hyp_complex`: the periodic
//! inverses, as unions of `ImageSet`s over the integers.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;

/// Periodic inverses describe finite complex points, never values at poles.
/// Keep unknown parameters, but exclude provably nonfinite/undefined targets.
fn admissible_periodic_target(value: &Expr) -> bool {
    crate::assume::ask(value, Fact::Finite) != Some(false)
        && !matches!(value.node(), Node::Special(Special::NaN))
}

/// Whether `e` contains an infinity or NaN, so that it names no complex point.
fn has_nonfinite_atom(e: &Expr) -> bool {
    !crate::util::atoms_where(e, |a| {
        matches!(
            a.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            )
        )
    })
    .is_empty()
}

/// One family of solutions, as a function of its offset.
type BranchFn<'a> = Box<dyn Fn(&Expr) -> Result<Expr> + 'a>;

/// An inverse branch: `F(y)` or `pi - F(y)` / `-F(y)` / `I*pi - F(y)`.
#[derive(Clone, Copy)]
pub(crate) enum Branch {
    /// `F(y)`.
    Plain(Func),
    /// `-F(y)`.
    Neg(Func),
    /// `c - F(y)` with `c` pi (`I*pi` with `imag`).
    Shift(Func, bool),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetInvertTrigContext {
    /// `_invert_trig_hyp_real(f, g_ys, symbol)`.
    fn invert_trig_hyp_real(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
}

impl SolvesetInvertTrigContext for crate::Context {
    fn invert_trig_hyp_real(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        let Node::Func(func, args) = f.node() else {
            return Ok((f.clone(), g_ys.clone()));
        };
        let arg0 = &args[0];
        let n = self.dummy(Some("n"), &[(Fact::Real, true)], None)?;
        let one = self.one();
        let none = || Ok((f.clone(), g_ys.clone()));
        let img = |body: Expr, set: &Expr| self.img(&n, &body, set);
        match func {
            Func::Sinh => {
                let b = self.func(Func::Asinh, std::slice::from_ref(&n))?;
                return self.invert_real_(arg0, &img(b, g_ys)?, symbol);
            }
            Func::Cosh | Func::Sech => {
                let dom = if *func == Func::Cosh {
                    self.interval(&one, &self.oo(), false, false)?
                } else {
                    self.interval(&self.zero(), &one, true, false)?
                };
                let mut d = self.intersect2(g_ys, &dom)?;
                if set_kind(&d) == Some(Compound::Intersection) {
                    if is_finiteset(g_ys) {
                        d = g_ys.clone();
                    } else {
                        return none();
                    }
                }
                let inv = if *func == Func::Cosh {
                    Func::Acosh
                } else {
                    Func::Asech
                };
                let a = self.func(inv, std::slice::from_ref(&n))?;
                let u = self.union2(&img(a.clone(), &d)?, &img(self.neg(&a)?, &d)?)?;
                return self.invert_real_(arg0, &u, symbol);
            }
            Func::Tanh => {
                let dom = self.interval(&self.int(-1), &one, true, true)?;
                let mut d = self.intersect2(g_ys, &dom)?;
                if set_kind(&d) == Some(Compound::Intersection) {
                    if is_finiteset(g_ys) {
                        d = g_ys.clone();
                    } else {
                        return none();
                    }
                }
                let a = self.func(Func::Atanh, std::slice::from_ref(&n))?;
                return self.invert_real_(arg0, &img(a, &d)?, symbol);
            }
            Func::Coth | Func::Csch => {
                let excl = if *func == Func::Coth {
                    self.interval(&self.int(-1), &one, false, false)?
                } else {
                    self.finite_set(vec![self.zero()], true)?
                };
                let mut d = self.set_complement(g_ys, &excl, true)?;
                if set_kind(&d) == Some(Compound::Complement) {
                    if is_finiteset(g_ys) {
                        d = g_ys.clone();
                    } else {
                        return none();
                    }
                }
                let inv = if *func == Func::Coth {
                    Func::Acoth
                } else {
                    Func::Acsch
                };
                let a = self.func(inv, std::slice::from_ref(&n))?;
                return self.invert_real_(arg0, &img(a, &d)?, symbol);
            }
            _ => {}
        }
        if !crate::util::is_trig_func(*func) || !is_finiteset(g_ys) {
            return none();
        }
        let pi = self.special(Special::Pi);
        let two_pi = self.mul([self.int(2), pi.clone()])?;
        let outside = || -> Result<Expr> {
            let a = self.interval(&self.neg_oo(), &self.int(-1), false, false)?;
            let b = self.interval(&one, &self.oo(), false, false)?;
            self.union2(&a, &b)
        };
        let unit = || self.interval(&self.int(-1), &one, false, false);
        let (invs, period, rng): (Vec<Branch>, Expr, Expr) = match func {
            Func::Sin => (
                vec![Branch::Plain(Func::Asin), Branch::Shift(Func::Asin, false)],
                two_pi,
                unit()?,
            ),
            Func::Cos => (
                vec![Branch::Plain(Func::Acos), Branch::Neg(Func::Acos)],
                two_pi,
                unit()?,
            ),
            Func::Tan => (vec![Branch::Plain(Func::Atan)], pi, self.reals()),
            Func::Cot => (vec![Branch::Plain(Func::Acot)], pi, self.reals()),
            Func::Sec => (
                vec![Branch::Plain(Func::Asec), Branch::Neg(Func::Asec)],
                two_pi,
                outside()?,
            ),
            _ => (
                vec![Branch::Plain(Func::Acsc), Branch::Shift(Func::Acsc, false)],
                two_pi,
                outside()?,
            ),
        };
        let ni = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
        let ints = self.set_singleton(Compound::Integers);
        let mut sets = vec![];
        for g in self.elements(g_ys).to_vec() {
            let mut parts = vec![];
            for b in &invs {
                // `period*n + inv(g)` with Python's `+` (an AccumBounds
                // inverse absorbs the real term).
                let body = self.py_add(
                    &self.mul([period.clone(), ni.clone()])?,
                    &self.branch(*b, &g)?,
                )?;
                parts.push(self.img(&ni, &body, &ints)?);
            }
            let invsimg = self.set_union(parts, true)?;
            let (inv_f, inv_g_ys) = self.invert_real_(arg0, &invsimg, symbol)?;
            sets.push(if inv_f == *symbol {
                let conds = self.set_contains(&rng, &g)?;
                self.condition_set(symbol, &conds, &inv_g_ys)?
            } else {
                let eq = self.relational(Compound::Equality, f, &g)?;
                self.condition_set(symbol, &eq, &self.reals())?
            });
        }
        Ok((symbol.clone(), self.set_union(sets, true)?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetInvertTrigContextInternal {
    fn branch(&self, b: Branch, y: &Expr) -> Result<Expr>;
    /// `_invert_trig_hyp_complex(f, g_ys, symbol)`.
    fn invert_trig_hyp_complex(&self, f: &Expr, g_ys: &Expr, symbol: &Expr)
    -> Result<(Expr, Expr)>;
}

impl SolvesetInvertTrigContextInternal for crate::Context {
    fn branch(&self, b: Branch, y: &Expr) -> Result<Expr> {
        match b {
            Branch::Plain(f) => self.func(f, std::slice::from_ref(y)),
            Branch::Neg(f) => self.neg(&self.func(f, std::slice::from_ref(y))?),
            Branch::Shift(f, imag) => {
                let pi = self.special(Special::Pi);
                let c = if imag {
                    self.mul([self.imaginary_unit(), pi])?
                } else {
                    pi
                };
                self.py_sub(&c, &self.func(f, std::slice::from_ref(y))?)
            }
        }
    }
    fn invert_trig_hyp_complex(
        &self,
        f: &Expr,
        g_ys: &Expr,
        symbol: &Expr,
    ) -> Result<(Expr, Expr)> {
        let Node::Func(func, args) = f.node() else {
            return Ok((f.clone(), g_ys.clone()));
        };
        if !is_finiteset(g_ys) {
            return Ok((f.clone(), g_ys.clone()));
        }
        let arg0 = &args[0];
        let pi = self.special(Special::Pi);
        let ints = self.set_singleton(Compound::Integers);
        if crate::util::is_trig_func(*func) {
            let n = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
            let two_n_pi = self.mul([self.int(2), n.clone(), pi.clone()])?;
            let n_pi = self.mul([n.clone(), pi.clone()])?;
            let branches: Vec<BranchFn<'_>> = match func {
                Func::Sin | Func::Csc => {
                    let ff = if *func == Func::Sin {
                        Func::Asin
                    } else {
                        Func::Acsc
                    };
                    let (t1, t2, p) = (two_n_pi.clone(), two_n_pi.clone(), pi.clone());
                    vec![
                        Box::new(move |a: &Expr| {
                            self.py_add(&t1, &self.func(ff, std::slice::from_ref(a))?)
                        }),
                        Box::new(move |a: &Expr| {
                            let t = self.add([t2.clone(), p.clone()])?;
                            self.py_sub(&t, &self.func(ff, std::slice::from_ref(a))?)
                        }),
                    ]
                }
                Func::Cos | Func::Sec => {
                    let ff = if *func == Func::Cos {
                        Func::Acos
                    } else {
                        Func::Asec
                    };
                    let (t1, t2) = (two_n_pi.clone(), two_n_pi.clone());
                    vec![
                        Box::new(move |a: &Expr| {
                            self.py_add(&t1, &self.func(ff, std::slice::from_ref(a))?)
                        }),
                        Box::new(move |a: &Expr| {
                            self.py_sub(&t2, &self.func(ff, std::slice::from_ref(a))?)
                        }),
                    ]
                }
                _ => {
                    let ff = if *func == Func::Tan {
                        Func::Atan
                    } else {
                        Func::Acot
                    };
                    let t = n_pi.clone();
                    vec![Box::new(move |a: &Expr| {
                        self.py_add(&t, &self.func(ff, std::slice::from_ref(a))?)
                    })]
                }
            };
            let mut invs = self.empty_set();
            for l in &branches {
                let mut parts = vec![];
                for g in self
                    .elements(g_ys)
                    .iter()
                    .filter(|g| admissible_periodic_target(g))
                {
                    // tan(z) = +-I and cot(z) = +-I have no solution: the
                    // inverse value there is infinite (atan(I) = oo*I).
                    let body = l(g)?;
                    if !has_nonfinite_atom(&body) {
                        parts.push(self.img(&n, &body, &ints)?);
                    }
                }
                let u = self.set_union(parts, true)?;
                invs = self.union2(&invs, &u)?;
            }
            return self.invert_complex_(arg0, &invs, symbol);
        }
        if !crate::util::is_hyp_func(*func) {
            return Ok((f.clone(), g_ys.clone()));
        }
        let ipi = self.mul([self.imaginary_unit(), pi.clone()])?;
        let two_ipi = self.mul([self.int(2), ipi.clone()])?;
        let one = self.one();
        let (invs, period, excl): (Vec<Branch>, Expr, Vec<Expr>) = match func {
            Func::Sinh => (
                vec![Branch::Plain(Func::Asinh), Branch::Shift(Func::Asinh, true)],
                two_ipi,
                vec![],
            ),
            Func::Cosh => (
                vec![Branch::Plain(Func::Acosh), Branch::Neg(Func::Acosh)],
                two_ipi,
                vec![],
            ),
            Func::Tanh => (
                vec![Branch::Plain(Func::Atanh)],
                ipi,
                vec![self.int(-1), one.clone()],
            ),
            Func::Coth => (
                vec![Branch::Plain(Func::Acoth)],
                ipi,
                vec![self.int(-1), one.clone()],
            ),
            Func::Sech => (
                vec![Branch::Plain(Func::Asech), Branch::Neg(Func::Asech)],
                two_ipi,
                vec![self.zero()],
            ),
            _ => (
                vec![Branch::Plain(Func::Acsch), Branch::Shift(Func::Acsch, true)],
                two_ipi,
                vec![self.zero()],
            ),
        };
        let n = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
        let mut sets = vec![];
        for g in self
            .elements(g_ys)
            .iter()
            .filter(|g| admissible_periodic_target(g))
        {
            let mut parts = vec![];
            for b in &invs {
                let body =
                    self.add([self.mul([period.clone(), n.clone()])?, self.branch(*b, g)?])?;
                parts.push(self.img(&n, &body, &ints)?);
            }
            let invsimg = self.set_union(parts, true)?;
            let (inv_f, inv_g_ys) = self.invert_complex_(arg0, &invsimg, symbol)?;
            sets.push(if inv_f == *symbol {
                let mut c = vec![];
                for e in &excl {
                    c.push(self.relational(Compound::Unequality, g, e)?);
                }
                let conds = self.and_or(true, c)?;
                self.condition_set(symbol, &conds, &inv_g_ys)?
            } else {
                let eq = self.relational(Compound::Equality, f, g)?;
                self.condition_set(symbol, &eq, &self.complexes())?
            });
        }
        Ok((symbol.clone(), self.set_union(sets, true)?))
    }
}

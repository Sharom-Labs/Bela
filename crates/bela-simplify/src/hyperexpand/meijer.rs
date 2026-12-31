//! The Meijer G-function half of `sympy/simplify/hyperexpand.py`:
//! `G_Function.compute_buckets`, the `MeijerFormulaCollection`
//! (`add_meijerg_formulae`: the upper incomplete gamma function and Si/Ci),
//! `devise_plan_meijer`, and `_meijergexpand` (order reduction, a direct
//! formula, else Slater's theorem at zero and at infinity, with the choice
//! between them).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Number;

use super::ops::{MeijerShift, MeijerUnShift};
use super::{GFn, Mat, Op, Rewrite};

/// The matcher of a Meijer formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeijerMatcher {
    /// `detect_uppergamma`.
    Uppergamma,
    /// `detect_3113`.
    Si3113,
}

/// A `MeijerFormula`: `func(z) = C*B` with `z*d/dz B = M*B`.
#[derive(Clone, Debug)]
pub struct MeijerFormula {
    pub func: GFn,
    pub z: Expr,
    pub symbols: Vec<Expr>,
    pub b: Vec<Expr>,
    pub c: Vec<Expr>,
    pub m: Mat,
    pub matcher: Option<MeijerMatcher>,
}

/// The formulas and their symbols `a, b, c, rho`.
pub struct MeijerColl {
    pub formulas: Vec<MeijerFormula>,
    a: Expr,
    rho: Expr,
}

/// SymPy's module-level `_meijercollection`, per context.
static MEIJER: Mutex<Vec<(Context, Arc<MeijerColl>)>> = Mutex::new(Vec::new());

/// A condition of `do_slater`: a Python `bool` (which the `is True` and
/// `is False` tests of `_meijergexpand` see) or a SymPy boolean (which
/// they don't, even `S.true` and `S.false`).
#[derive(Clone, Debug)]
pub(crate) enum Cond {
    Py(bool),
    Sym(Expr),
}

impl Cond {
    fn is(&self, v: bool) -> bool {
        matches!(self, Cond::Py(b) if *b == v)
    }
}

/// `expr.count(hyper)`: the hypergeometric functions in a preorder
/// traversal.
fn count_hyper(e: &Expr) -> i64 {
    let is_hyper = |n: &Expr| matches!(n.node(), Node::Func(Func::Hyper, _));
    let n = crate::per_node::count_occurrences(e, &is_hyper);
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandMeijerContext {
    /// `MeijerFormulaCollection()`, built once per context.
    fn hx_meijer_coll(&self) -> Result<Arc<MeijerColl>>;
    /// `MeijerFormula.try_instantiate(func)`.
    fn hx_meijer_instantiate(
        &self,
        coll: &MeijerColl,
        f: &MeijerFormula,
        func: &GFn,
    ) -> Result<Option<MeijerFormula>>;
    /// `MeijerFormulaCollection.lookup_origin(func)`.
    fn hx_meijer_lookup(&self, func: &GFn) -> Result<Option<MeijerFormula>>;
    /// The buckets of `compute_buckets` for one parameter list: by
    /// `_mod1`, in order of first appearance, each sorted by `x - x0`
    /// (descending when `flip`).
    fn hx_buckets(&self, params: &[Expr], flip: bool) -> Result<Vec<(Expr, Vec<Expr>)>>;
    /// `G_Function.compute_buckets()`.
    fn hx_compute_buckets(&self, g: &GFn) -> Result<[Vec<(Expr, Vec<Expr>)>; 4]>;
    /// `devise_plan_meijer(fro, to, z)`.
    fn hx_devise_plan_meijer(&self, fro: &GFn, to: &GFn, z: &Expr, x: &Expr) -> Result<Vec<Op>>;
    /// `_meijergexpand(func, z0, allow_hyper, rewrite, place)`.
    fn hx_meijergexpand(
        &self,
        func: &GFn,
        z0: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Expr>;
    /// `do_meijer` of `hyperexpand` for one `meijerg` node: `None` when
    /// it stays (or the answer has infinities).
    fn meijerg_hyperexpand_run(
        &self,
        e: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Option<Expr>>;
}

impl HyperexpandMeijerContext for crate::Context {
    fn hx_meijer_coll(&self) -> Result<Arc<MeijerColl>> {
        let lock = || MEIJER.lock().unwrap_or_else(|e| e.into_inner());
        let found = lock()
            .iter()
            .find(|(ctx, _)| ctx.ptr_eq(self))
            .map(|(_, coll)| coll.clone());
        if let Some(v) = found {
            return Ok(v);
        }
        let coll = Arc::new(self.hx_meijer_formulae()?);
        let mut cache = lock();
        if let Some((_, coll)) = cache.iter().find(|(ctx, _)| ctx.ptr_eq(self)) {
            return Ok(coll.clone());
        }
        cache.push((self.clone(), coll.clone()));
        Ok(coll)
    }
    fn hx_meijer_instantiate(
        &self,
        coll: &MeijerColl,
        f: &MeijerFormula,
        func: &GFn,
    ) -> Result<Option<MeijerFormula>> {
        let sig = |g: &GFn| (g.an.len(), g.ap.len(), g.bm.len(), g.bq.len());
        if sig(func) != sig(&f.func) {
            return Ok(None);
        }
        let Some(kind) = f.matcher else {
            return Ok(None);
        };
        let Some((subs, newfunc)) = self.hx_meijer_match(coll, kind, func)? else {
            return Ok(None);
        };
        let s = |e: &Expr| self.subs_dict(e, &subs);
        Ok(Some(MeijerFormula {
            func: newfunc,
            z: f.z.clone(),
            symbols: vec![],
            b: f.b.iter().map(s).collect::<Result<_>>()?,
            c: f.c.iter().map(s).collect::<Result<_>>()?,
            m: f.m
                .iter()
                .map(|r| r.iter().map(s).collect::<Result<Vec<_>>>())
                .collect::<Result<_>>()?,
            matcher: None,
        }))
    }
    fn hx_meijer_lookup(&self, func: &GFn) -> Result<Option<MeijerFormula>> {
        let coll = self.hx_meijer_coll()?;
        for f in &coll.formulas {
            if let Some(r) = self.hx_meijer_instantiate(&coll, f, func)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
    fn hx_buckets(&self, params: &[Expr], flip: bool) -> Result<Vec<(Expr, Vec<Expr>)>> {
        let mut out = self.hx_sift(params);
        for (_, items) in &mut out {
            let x0 = items[0].clone();
            let mut err = None;
            items.sort_by(|p, q| {
                // Translation by the common bucket origin cannot change
                // exact integer order. Avoid two temporary differences and
                // relational nodes for this common parameter shape.
                if let (Some(Number::Integer(p)), Some(Number::Integer(q))) =
                    (p.as_number(), q.as_number())
                {
                    return if flip { q.cmp(p) } else { p.cmp(q) };
                }
                let (dp, dq) = (self.sub_(p, &x0), self.sub_(q, &x0));
                let (l, r) = if flip { (&dq, &dp) } else { (&dp, &dq) };
                if l == r {
                    return Ordering::Equal;
                }
                match self.hx_lt(l, r) {
                    Ok(true) => Ordering::Less,
                    Ok(false) => match self.hx_lt(r, l) {
                        Ok(true) => Ordering::Greater,
                        Ok(false) => Ordering::Equal,
                        Err(e) => {
                            err.get_or_insert(e);
                            Ordering::Equal
                        }
                    },
                    Err(e) => {
                        err.get_or_insert(e);
                        Ordering::Equal
                    }
                }
            });
            if let Some(e) = err {
                return Err(e);
            }
        }
        Ok(out)
    }
    fn hx_compute_buckets(&self, g: &GFn) -> Result<[Vec<(Expr, Vec<Expr>)>; 4]> {
        Ok([
            self.hx_buckets(&g.an, true)?,
            self.hx_buckets(&g.ap, false)?,
            self.hx_buckets(&g.bm, false)?,
            self.hx_buckets(&g.bq, true)?,
        ])
    }
    fn hx_devise_plan_meijer(&self, fro: &GFn, to: &GFn, z: &Expr, x: &Expr) -> Result<Vec<Op>> {
        let mut f = fro.clone();
        let mut ops = Vec::new();
        // try_shift: the index of the first parameter of `which` that can
        // move by `diff` towards its counterpart, not blocked by `counter`.
        let find = |f: &[Expr], t: &[Expr], diff: i64, counter: &[Expr]| -> Result<Option<usize>> {
            for (idx, (a, b)) in f.iter().zip(t).enumerate() {
                let d = self.sub_(a, b);
                if crate::assume::facts(&d).integer() != Some(true) {
                    continue;
                }
                let q = self.div_(&self.sub_(b, a), &self.int(diff));
                if self.hx_lt(&self.zero(), &q)? && counter.iter().all(|c| a != c) {
                    return Ok(Some(idx));
                }
            }
            Ok(None)
        };
        let one = self.one();
        loop {
            let bmbq: Vec<Expr> = f.bm.iter().chain(&f.bq).cloned().collect();
            let anap: Vec<Expr> = f.an.iter().chain(&f.ap).cloned().collect();
            if let Some(i) = find(&f.an, &to.an, 1, &bmbq)? {
                ops.push(self.hx_meijer_unshift(MeijerUnShift::B, &f, i, z, x)?);
                f.an[i] = self.add_(vec![f.an[i].clone(), one.clone()]);
                continue;
            }
            if let Some(i) = find(&f.ap, &to.ap, 1, &bmbq)? {
                ops.push(self.hx_meijer_unshift(MeijerUnShift::D, &f, i, z, x)?);
                f.ap[i] = self.add_(vec![f.ap[i].clone(), one.clone()]);
                continue;
            }
            if let Some(i) = find(&f.bm, &to.bm, -1, &anap)? {
                ops.push(self.hx_meijer_unshift(MeijerUnShift::A, &f, i, z, x)?);
                f.bm[i] = self.sub_(&f.bm[i], &one);
                continue;
            }
            if let Some(i) = find(&f.bq, &to.bq, -1, &anap)? {
                ops.push(self.hx_meijer_unshift(MeijerUnShift::C, &f, i, z, x)?);
                f.bq[i] = self.sub_(&f.bq[i], &one);
                continue;
            }
            if let Some(i) = find(&f.an, &to.an, -1, &[])? {
                ops.push(self.hx_meijer_shift(MeijerShift::B, &f.an[i], x)?);
                f.an[i] = self.sub_(&f.an[i], &one);
                continue;
            }
            if let Some(i) = find(&f.ap, &to.ap, -1, &[])? {
                ops.push(self.hx_meijer_shift(MeijerShift::D, &f.ap[i], x)?);
                f.ap[i] = self.sub_(&f.ap[i], &one);
                continue;
            }
            if let Some(i) = find(&f.bm, &to.bm, 1, &[])? {
                ops.push(self.hx_meijer_shift(MeijerShift::A, &f.bm[i], x)?);
                f.bm[i] = self.add_(vec![f.bm[i].clone(), one.clone()]);
                continue;
            }
            if let Some(i) = find(&f.bq, &to.bq, 1, &[])? {
                ops.push(self.hx_meijer_shift(MeijerShift::C, &f.bq[i], x)?);
                f.bq[i] = self.add_(vec![f.bq[i].clone(), one.clone()]);
                continue;
            }
            break;
        }
        if f != *to {
            return Err(Error::NotImplemented("Could not devise plan.".into()));
        }
        ops.reverse();
        Ok(ops)
    }
    fn hx_meijergexpand(
        &self,
        func: &GFn,
        z0: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Expr> {
        let rewrite = if rewrite == Rewrite::Default {
            Rewrite::Off
        } else {
            rewrite
        };
        let func0 = func.clone();
        let (_, x) = self.hx_coll()?;
        // We will play games with analytic continuation - rather use a fresh symbol
        let z = self.dummy(Some("z"), &[], None)?;
        let (func, mut ops) = self.hx_reduce_order_meijer(func, &x)?;

        // Try to find a direct formula
        if let Some(f) = self.hx_meijer_lookup(&func)? {
            ops.extend(self.hx_devise_plan_meijer(&f.func, &func, &z, &x)?);
            let at = |e: &Expr| self.subs_(e, &f.z, &z);
            let c0 = f.c.iter().map(at).collect::<Result<Vec<_>>>()?;
            let m0 =
                f.m.iter()
                    .map(|r| r.iter().map(at).collect::<Result<Vec<_>>>())
                    .collect::<Result<Vec<_>>>()?;
            let deriv = |v: &[Expr]| self.hx_deriv(v, &m0, &z);
            let c = self.hx_apply_all(&c0, &ops, &deriv)?;
            let c = c
                .iter()
                .map(|e| self.hx_simp(e, &z))
                .collect::<Result<Vec<_>>>()?;
            let mut terms = vec![];
            for (ci, bi) in c.iter().zip(&f.b) {
                terms.push(self.mul_(vec![ci.clone(), at(bi)?]));
            }
            let r = self.subs_(&self.add_(terms), &z, z0)?;
            return self.powdenest_polar(&r);
        }

        let t = self.dummy(Some("t"), &[], None)?;
        let (slater1, cond1) =
            self.hx_do_slater(&func.an, &func.bm, &func.ap, &func.bq, &z, z0, &ops, &t)?;

        let tr =
            |l: &[Expr]| -> Vec<Expr> { l.iter().map(|v| self.sub_(&self.one(), v)).collect() };
        // op._poly = Poly(op._poly.subs({z: 1/t, _x: -_x}), _x)
        let inv_t = self.div_(&self.one(), &t);
        let mut ops2 = Vec::with_capacity(ops.len());
        for op in &ops {
            let mut terms = vec![];
            for (k, c) in op.coeffs.iter().enumerate() {
                let c = self.subs_(c, &z, &inv_t)?;
                terms.push(self.mul_(vec![c, self.pow_(&self.neg_(&x), &self.int(k as i64))]));
            }
            let mut o = self.hx_op(&self.add_(terms), &x)?;
            o.label = op.label.clone();
            o.kind = op.kind;
            ops2.push(o);
        }
        let inv_z0 = self.div_(&self.one(), z0);
        let (slater2, cond2) = self.hx_do_slater(
            &tr(&func.bm),
            &tr(&func.an),
            &tr(&func.bq),
            &tr(&func.ap),
            &t,
            &inv_z0,
            &ops2,
            &t,
        )?;

        let slater1 = self.powdenest_polar(&self.subs_(&slater1, &z, z0)?)?;
        let slater2 = self.powdenest_polar(&self.subs_(&slater2, &t, &inv_z0)?)?;
        let mut cond1 = cond1;
        let mut cond2 = match cond2 {
            Cond::Sym(c) => Cond::Sym(self.subs_(&c, &t, &self.div_(&self.one(), &z))?),
            c => c,
        };

        let m = self.hx_g_expr(&func, &z)?;
        let delta = self.meijerg_delta(&m);
        let p = func.an.len() + func.ap.len();
        let q = func.bm.len() + func.bq.len();
        let zero = self.zero();
        // In the balanced case the two radial expansions need not agree on
        // the unit circle. Do not use the boundary continuation where the
        // continuity condition Re(nu) < -1 is known to fail. With symbolic
        // parameters the formula is the generic one.
        let connected = self.hx_lt(&zero, &delta)?
            || (delta.is_zero()
                && p == q
                && self.polar_lift_(z0) == self.polar_lift_(&self.one())
                && {
                    let sum = |first: &[Expr], second: &[Expr]| {
                        self.add_(first.iter().chain(second).cloned().collect())
                    };
                    let nu = self.sub_(&sum(&func0.bm, &func0.bq), &sum(&func0.an, &func0.ap));
                    self.hx_bool(self.relational(
                        Compound::StrictLessThan,
                        &self.func(Func::Re, &[nu])?,
                        &self.int(-1),
                    ))? != Some(false)
                });
        if connected {
            // The condition delta > 0 means that the convergence region is
            // connected. Any expression we find can be continued analytically
            // to the entire convergence region.
            if !cond1.is(false) {
                cond1 = Cond::Py(true);
            }
            if !cond2.is(false) {
                cond2 = Cond::Py(true);
            }
        }

        let rw = |e: &Expr, cond: &Cond| -> Result<Expr> {
            let nonrep = match rewrite {
                Rewrite::NonRep => true,
                Rewrite::NonRepSmall => false,
                _ => cond.is(true),
            };
            self.hx_rewrite_rep(e, nonrep)
        };
        let slater1 = rw(&slater1, &cond1)?;
        let slater2 = rw(&slater2, &cond2)?;

        if !cond1.is(false) && !cond2.is(false) {
            // If one condition is False, there is no choice.
            match place {
                Some(pl) if pl.is_zero() => cond2 = Cond::Py(false),
                Some(pl) if matches!(pl.node(), Node::Special(Special::ComplexInfinity)) => {
                    cond1 = Cond::Py(false)
                }
                _ => {}
            }
        }

        if let Cond::Sym(c) = &cond1 {
            cond1 = Cond::Sym(self.subs_(c, &z, z0)?);
        }
        if let Cond::Sym(c) = &cond2 {
            cond2 = Cond::Sym(self.subs_(c, &z, z0)?);
        }

        let weight = |e: &Expr, cond: &Cond| -> (i64, i64, i64) {
            let mut c0 = if cond.is(true) {
                0
            } else if cond.is(false) {
                1
            } else {
                2
            };
            if crate::traverse::has_node(e, |n| {
                matches!(
                    n.node(),
                    Node::Special(
                        Special::Infinity
                            | Special::NegativeInfinity
                            | Special::ComplexInfinity
                            | Special::NaN
                    )
                )
            }) {
                c0 = 3;
            }
            (c0, count_hyper(e), self.count_ops(e))
        };
        let w1 = weight(&slater1, &cond1);
        let w2 = weight(&slater2, &cond2);
        // min(w1, w2) <= (0, 1, oo)
        let lo = w1.min(w2);
        if lo.0 < 0 || (lo.0 == 0 && lo.1 <= 1) {
            return Ok(if w1 < w2 { slater1 } else { slater2 });
        }
        let g0 = self.hx_g_expr(&func0, z0)?;
        let as_expr = |c: Cond| match c {
            Cond::Py(true) => self.special(Special::True),
            Cond::Py(false) => self.special(Special::False),
            Cond::Sym(e) => e,
        };
        let r = self.piecewise(
            vec![
                (slater1, as_expr(cond1)),
                (slater2, as_expr(cond2)),
                (g0.clone(), self.special(Special::True)),
            ],
            true,
        );
        if w1.0.max(w2.0) <= 1 && w1.1.max(w2.1) <= 1 {
            return Ok(r);
        }
        // We couldn't find an expression without hypergeometric functions.
        if count_hyper(&r) == 0 || allow_hyper {
            return Ok(r);
        }
        Ok(g0)
    }
    fn meijerg_hyperexpand_run(
        &self,
        e: &Expr,
        allow_hyper: bool,
        rewrite: Rewrite,
        place: Option<&Expr>,
    ) -> Result<Option<Expr>> {
        let Node::Func(Func::Meijerg, a) = e.node() else {
            return Ok(None);
        };
        let [an, ap, bm, bq] = crate::build::hyper_node::meijerg_parts(a);
        let func = self.hx_gfn(an.to_vec(), ap.to_vec(), bm.to_vec(), bq.to_vec());
        let r = self.hx_meijergexpand(&func, &a[2], allow_hyper, rewrite, place)?;
        let bad = crate::traverse::has_node(&r, |n| {
            matches!(
                n.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            )
        });
        if bad || r == *e {
            return Ok(None);
        }
        Ok(Some(r))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HyperexpandMeijerContextInternal {
    /// `add_meijerg_formulae`.
    fn hx_meijer_formulae(&self) -> Result<MeijerColl>;
    /// `_mod1((x - y).simplify())`.
    fn hx_mod1_simp(&self, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `bool(x - y > 0)`.
    fn hx_gt0(&self, x: &Expr, y: &Expr) -> Result<bool>;
    /// The matcher of a formula: the substitution of its symbols and the
    /// instantiated function, or `None`.
    fn hx_meijer_match(
        &self,
        coll: &MeijerColl,
        kind: MeijerMatcher,
        func: &GFn,
    ) -> Result<Option<(Vec<(Expr, Expr)>, GFn)>>;
    /// `meijerg(an, ap, bm, bq, z)`.
    fn hx_g_expr(&self, g: &GFn, z: &Expr) -> Result<Expr>;
    /// `do_slater(an, bm, ap, bq, z, zfinal)` of `_meijergexpand`: the
    /// sum of residues and its condition (`False` when Slater's theorem
    /// doesn't apply).
    fn hx_do_slater(
        &self,
        an: &[Expr],
        bm: &[Expr],
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        zfinal: &Expr,
        ops: &[Op],
        t: &Expr,
    ) -> Result<(Expr, Cond)>;
    /// `int(round(b))` for a number `b` that is an integer modulo 1 (a
    /// Float like `3.0`), else `b`.
    fn hx_round_integer(&self, b: &Expr) -> Expr;
    /// `int(round(x))` of a real number.
    fn hx_round_int(&self, x: &Expr) -> Result<i64>;
}

impl HyperexpandMeijerContextInternal for crate::Context {
    fn hx_meijer_formulae(&self) -> Result<MeijerColl> {
        let a = self.dummy(Some("a"), &[], None)?;
        let b = self.dummy(Some("b"), &[], None)?;
        let c = self.dummy(Some("c"), &[], None)?;
        let z = self.dummy(Some("z"), &[], None)?;
        let rho = self.dummy(Some("rho"), &[], None)?;
        let symbols = vec![a.clone(), b, c, rho.clone()];
        let one = self.one();
        let half = self.half();
        let gamma = |e: Expr| self.func_(Func::Gamma, vec![e]);
        let g1a = gamma(self.sub_(&one, &a));
        let a_rho = self.add_(vec![a.clone(), rho.clone()]);
        let f1 = MeijerFormula {
            func: self.hx_gfn(
                vec![a_rho.clone()],
                vec![],
                vec![rho.clone(), a_rho.clone()],
                vec![],
            ),
            z: z.clone(),
            symbols: symbols.clone(),
            b: vec![
                self.mul_(vec![
                    g1a.clone(),
                    self.pow_(&z, &rho),
                    self.func_(Func::Exp, vec![z.clone()]),
                    self.func_(Func::Uppergamma, vec![a.clone(), z.clone()]),
                ]),
                self.mul_(vec![g1a, self.pow_(&z, &a_rho)]),
            ],
            c: vec![one.clone(), self.zero()],
            m: vec![
                vec![self.add_(vec![rho.clone(), z.clone()]), self.int(-1)],
                vec![self.zero(), a_rho.clone()],
            ],
            matcher: Some(MeijerMatcher::Uppergamma),
        };
        let two_sqz = self.mul_(vec![self.int(2), self.pow_(&z, &half)]);
        let s = self.func_(Func::Sin, vec![two_sqz.clone()]);
        let c_ = self.func_(Func::Cos, vec![two_sqz.clone()]);
        let pi = self.special(Special::Pi);
        let s_ = self.sub_(
            &self.func_(Func::Si, vec![two_sqz.clone()]),
            &self.div_(&pi, &self.int(2)),
        );
        let ci = self.func_(Func::Ci, vec![two_sqz]);
        let sqrt_pi = self.pow_(&pi, &half);
        let a_h = self.sub_(&a, &half);
        let f2 = MeijerFormula {
            func: self.hx_gfn(
                vec![a.clone()],
                vec![],
                vec![a.clone(), a.clone(), a_h.clone()],
                vec![],
            ),
            z: z.clone(),
            symbols,
            b: vec![
                self.mul_(vec![
                    sqrt_pi.clone(),
                    self.pow_(&z, &a_h),
                    self.sub_(
                        &self.mul_(vec![c_.clone(), s_.clone()]),
                        &self.mul_(vec![s.clone(), ci.clone()]),
                    ),
                ]),
                self.mul_(vec![
                    sqrt_pi.clone(),
                    self.pow_(&z, &a),
                    self.add_(vec![self.mul_(vec![s, s_]), self.mul_(vec![c_, ci])]),
                ]),
                self.mul_(vec![sqrt_pi, self.pow_(&z, &a)]),
            ],
            c: vec![self.int(-2), self.zero(), self.zero()],
            m: vec![
                vec![a_h, self.int(-1), self.zero()],
                vec![z.clone(), a.clone(), half],
                vec![self.zero(), self.zero(), a.clone()],
            ],
            matcher: Some(MeijerMatcher::Si3113),
        };
        Ok(MeijerColl {
            formulas: vec![f1, f2],
            a,
            rho,
        })
    }
    fn hx_mod1_simp(&self, x: &Expr, y: &Expr) -> Result<Expr> {
        let d = self.simplify(&self.sub_(x, y), crate::settings::SimplifyOpts::default())?;
        Ok(self.hx_mod1(&d))
    }
    fn hx_gt0(&self, x: &Expr, y: &Expr) -> Result<bool> {
        self.hx_lt(&self.zero(), &self.sub_(x, y))
    }
    fn hx_meijer_match(
        &self,
        coll: &MeijerColl,
        kind: MeijerMatcher,
        func: &GFn,
    ) -> Result<Option<(Vec<(Expr, Expr)>, GFn)>> {
        let half = self.half();
        match kind {
            MeijerMatcher::Uppergamma => {
                let x = func.an[0].clone();
                let (mut y, mut z) = (func.bm[0].clone(), func.bm[1].clone());
                let mut swapped = false;
                if self.hx_mod1_simp(&x, &y)?.is_zero() {
                    swapped = true;
                    std::mem::swap(&mut y, &mut z);
                }
                if !self.hx_mod1_simp(&x, &z)?.is_zero() || self.hx_gt0(&x, &z)? {
                    return Ok(None);
                }
                let l = if swapped {
                    vec![x.clone(), y.clone()]
                } else {
                    vec![y.clone(), x.clone()]
                };
                let subs = vec![
                    (coll.rho.clone(), y.clone()),
                    (coll.a.clone(), self.sub_(&x, &y)),
                ];
                Ok(Some((subs, self.hx_gfn(vec![x], vec![], l, vec![]))))
            }
            MeijerMatcher::Si3113 => {
                let x = func.an[0].clone();
                let (u, v, w) = (func.bm[0].clone(), func.bm[1].clone(), func.bm[2].clone());
                let zero = self.zero();
                let (sig, x1, x2, y);
                if self.hx_mod1_simp(&u, &v)? == zero {
                    if self.hx_mod1_simp(&v, &w)? == zero {
                        return Ok(None);
                    }
                    sig = [half.clone(), half.clone(), zero.clone()];
                    (x1, x2, y) = (u, v, w);
                } else if self.hx_mod1_simp(&x, &u)? == zero {
                    sig = [half.clone(), zero.clone(), half.clone()];
                    (x1, y, x2) = (u, v, w);
                } else {
                    sig = [zero.clone(), half.clone(), half.clone()];
                    (y, x1, x2) = (u, v, w);
                }
                if self.hx_mod1_simp(&x, &x1)? != zero
                    || self.hx_mod1_simp(&x, &x2)? != zero
                    || self.hx_mod1_simp(&x, &y)? != half
                    || self.hx_gt0(&x, &x1)?
                    || self.hx_gt0(&x, &x2)?
                {
                    return Ok(None);
                }
                let xh = self.sub_(&x, &half);
                let bm = sig
                    .iter()
                    .map(|t| self.add_(vec![xh.clone(), t.clone()]))
                    .collect();
                Ok(Some((
                    vec![(coll.a.clone(), x.clone())],
                    self.hx_gfn(vec![x], vec![], bm, vec![]),
                )))
            }
        }
    }
    fn hx_g_expr(&self, g: &GFn, z: &Expr) -> Result<Expr> {
        self.meijerg_new(&g.an, &g.ap, &g.bm, &g.bq, z, true)
    }
    fn hx_do_slater(
        &self,
        an: &[Expr],
        bm: &[Expr],
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        zfinal: &Expr,
        ops: &[Op],
        t: &Expr,
    ) -> Result<(Expr, Cond)> {
        let f = Cond::Py(false);
        // G_Function(an, bm, ap, bq).compute_buckets(): its ap are bm here
        let g = self.hx_gfn(an.to_vec(), bm.to_vec(), ap.to_vec(), bq.to_vec());
        let pbm = self.hx_buckets(&g.ap, false)?;
        let pap = self.hx_buckets(&g.bm, false)?;
        let lookup = |b: &[(Expr, Vec<Expr>)], k: &Expr| -> Option<Vec<Expr>> {
            b.iter().find(|(m, _)| m == k).map(|(_, v)| v.clone())
        };
        // can_do
        for (m, items) in &pbm {
            if items.len() > 1 {
                let l = lookup(&pap, m).map_or(0, |v| v.len());
                if l + 1 < items.len() {
                    return Ok((self.zero(), f));
                }
            }
        }
        let (p, q) = (an.len() + ap.len(), bm.len() + bq.len());
        let cond = match p.cmp(&q) {
            Ordering::Less => Cond::Py(true),
            Ordering::Equal => Cond::Sym(self.relational(
                Compound::StrictLessThan,
                &self.func_(Func::Abs, vec![z.clone()]),
                &self.one(),
            )?),
            Ordering::Greater => return Ok((self.zero(), f)),
        };
        let one = self.one();
        let gamma = |e: Expr| self.func_(Func::Gamma, vec![e]);
        // polar_lift(S.NegativeOne**k): exp_polar(0) or exp_polar(I*pi)
        let neg1_pow =
            |k: i64| self.polar_lift_(&self.int(if k.rem_euclid(2) == 0 { 1 } else { -1 }));
        let zd = |v: &[Expr]| -> Result<Vec<Expr>> {
            v.iter()
                .map(|f| Ok(self.mul_(vec![z.clone(), self.diff1(f, z)?])))
                .collect()
        };
        let mut res = vec![];
        for (m, items) in &pbm {
            if items.len() == 1 {
                let bh = items[0].clone();
                let mut num = vec![];
                let mut den = vec![];
                let mut bo = bm.to_vec();
                if let Some(i) = bo.iter().position(|b| *b == bh) {
                    bo.remove(i);
                }
                for bj in &bo {
                    num.push(gamma(self.sub_(bj, &bh)));
                }
                for aj in an {
                    num.push(gamma(
                        self.sub_(&self.add_(vec![one.clone(), bh.clone()]), aj),
                    ));
                }
                for bj in bq {
                    den.push(gamma(
                        self.sub_(&self.add_(vec![one.clone(), bh.clone()]), bj),
                    ));
                }
                for aj in ap {
                    den.push(gamma(self.sub_(aj, &bh)));
                }
                let fac = self.div_(&self.mul_(num), &self.mul_(den));
                let nap: Vec<Expr> = an
                    .iter()
                    .chain(ap)
                    .map(|a| self.sub_(&self.add_(vec![one.clone(), bh.clone()]), a))
                    .collect();
                let nbq: Vec<Expr> = bo
                    .iter()
                    .chain(bq)
                    .map(|b| self.sub_(&self.add_(vec![one.clone(), bh.clone()]), b))
                    .collect();
                let k = neg1_pow(ap.len() as i64 - bm.len() as i64);
                let harg = self.mul_(vec![k.clone(), zfinal.clone()]);
                let premult = self.pow_(&self.div_(t, &k), &bh);
                let func = self.hx_fn(nap, nbq);
                let hyp = self.hx_expand(&func, &harg, ops, t, &premult, &bh, Rewrite::Off)?;
                res.push(self.mul_(vec![fac, hyp]));
            } else {
                let pbm_m = items;
                let pap_m = lookup(&pap, m).ok_or_else(|| Error::Key(format!("{m}")))?;
                let b_ = pbm_m[0].clone();
                let ki: Vec<Expr> = pbm_m[1..].iter().map(|bi| self.sub_(bi, &b_)).collect();
                let u = ki.len();
                let li: Vec<Expr> = pap_m
                    .iter()
                    .take(u + 1)
                    .map(|ai| self.sub_(ai, &b_))
                    .collect();
                let mut bo = bm.to_vec();
                for b in pbm_m {
                    if let Some(i) = bo.iter().position(|x| x == b) {
                        bo.remove(i);
                    }
                }
                let mut ao = ap.to_vec();
                for a in pap_m.iter().take(u) {
                    if let Some(i) = ao.iter().position(|x| x == a) {
                        ao.remove(i);
                    }
                }
                let lu = li
                    .last()
                    .cloned()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                let di: Vec<Expr> = li.iter().zip(&ki).map(|(l, k)| self.sub_(l, k)).collect();

                // We first work out the integrand:
                let s = self.dummy(Some("s"), &[], None)?;
                let mut num = vec![self.pow_(z, &s)];
                let mut den = vec![];
                for b in bm {
                    let b = self.hx_round_integer(b);
                    num.push(gamma(self.sub_(&b, &s)));
                }
                for a in an {
                    num.push(gamma(self.add_(vec![self.sub_(&one, a), s.clone()])));
                }
                for b in bq {
                    den.push(gamma(self.add_(vec![self.sub_(&one, b), s.clone()])));
                }
                for a in ap {
                    den.push(gamma(self.sub_(a, &s)));
                }
                let integrand = self.div_(&self.mul_(num), &self.mul_(den));
                let integrand = self.expand_func(&integrand, true)?;

                // Now sum the finitely many residues:
                let nres = self.hx_round_int(&lu)?;
                for r in 0..nres {
                    let resid =
                        self.residue(&integrand, &s, &self.add_(vec![b_.clone(), self.int(r)]))?;
                    let resid = self.hx_apply_all(&[resid], ops, &zd)?.remove(0);
                    res.push(self.neg_(&resid));
                }

                // Now the hypergeometric term.
                let au = self.add_(vec![b_.clone(), lu.clone()]);
                let k = neg1_pow((ao.len() + bo.len() + 1) as i64);
                let harg = self.mul_(vec![k.clone(), zfinal.clone()]);
                let premult = self.pow_(&self.div_(t, &k), &au);
                let one_au = self.add_(vec![one.clone(), au.clone()]);
                let mut nap: Vec<Expr> =
                    an.iter().chain(ap).map(|a| self.sub_(&one_au, a)).collect();
                nap.push(one.clone());
                let nbq: Vec<Expr> = bm.iter().chain(bq).map(|b| self.sub_(&one_au, b)).collect();
                let func = self.hx_fn(nap, nbq);
                let hyp = self.hx_expand(&func, &harg, ops, t, &premult, &au, Rewrite::Off)?;

                let neg1 = self.int(-1);
                let mut cn = vec![self.div_(
                    &self.pow_(&neg1, &lu),
                    &self.func_(Func::Factorial, vec![lu.clone()]),
                )];
                let mut cd = vec![];
                for i in 0..u {
                    cn.push(self.div_(
                        &self.pow_(&neg1, &di[i]),
                        &self.func_(
                            Func::RisingFactorial,
                            vec![
                                self.add_(vec![self.sub_(&lu, &li[i]), one.clone()]),
                                di[i].clone(),
                            ],
                        ),
                    ));
                }
                for a in an {
                    cn.push(gamma(self.sub_(&one_au, a)));
                }
                for b in &bo {
                    cn.push(gamma(self.sub_(b, &au)));
                }
                for a in &ao {
                    cd.push(gamma(self.sub_(a, &au)));
                }
                for b in bq {
                    cd.push(gamma(self.sub_(&one_au, b)));
                }
                let c = self.div_(&self.mul_(cn), &self.mul_(cd));
                res.push(self.mul_(vec![c, hyp]));
            }
        }
        Ok((self.add_(res), cond))
    }
    fn hx_round_integer(&self, b: &Expr) -> Expr {
        match b.as_number() {
            Some(Number::Float(_)) => {
                let m = self.func_(Func::Mod, vec![b.clone(), self.one()]);
                if m.is_zero() || m.as_number().is_some_and(|n| n.is_zero()) {
                    if let Ok(v) = self.hx_round_int(b) {
                        return self.int(v);
                    }
                }
                b.clone()
            }
            _ => b.clone(),
        }
    }
    fn hx_round_int(&self, x: &Expr) -> Result<i64> {
        match x.as_number() {
            Some(Number::Integer(i)) => i
                .to_i64()
                .ok_or_else(|| Error::Unsupported("a huge number of residues".into())),
            Some(n) => Ok(n.to_f64().round() as i64),
            None => Err(Error::Type(format!("cannot determine truth value of {x}"))),
        }
    }
}

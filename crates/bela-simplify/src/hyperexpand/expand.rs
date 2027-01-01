//! `_hyperexpand(func, z, ops0, z0, premult, prem, rewrite)` of
//! `sympy/simplify/hyperexpand.py`: order reduction, the polynomial and
//! shifted-sum cases, the special values at 1 and -1, then a formula of the
//! collection (or a Lerch transcendent formula, or
//! `build_hypergeometric_formula`, an answer in simpler hypergeometric
//! functions) reached by the operators of `devise_plan`; the result is
//! `powdenest(r, polar=True)` with its hypergeometric functions at special
//! values replaced.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::{Arc, Mutex};

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;
use crate::traverse::post_order;

use super::{Coll, HyperFn, Mat, Op, Rep};

pub use crate::ext::hyperexpand::Rewrite;

/// A formula: `func(z) = C*B` with `z*d/dz B = M*B` (`Formula`).
#[derive(Clone, Debug)]
pub struct HxFormula {
    pub func: HyperFn,
    pub z: Expr,
    pub symbols: Vec<Expr>,
    pub b: Vec<Expr>,
    pub c: Vec<Expr>,
    pub m: Mat,
}

/// SymPy's module-level `_collection` (and `_x`), per context.
static COLLECTION: Mutex<Vec<(Context, Arc<Coll>, Expr)>> = Mutex::new(Vec::new());

/// `e.has(hyper)`.
pub(crate) fn has_hyper(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(Func::Hyper, _)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandExpandContext {
    /// `FormulaCollection()`, built once per context (SymPy's global
    /// `_collection`), with the operator variable `_x`.
    fn hx_coll(&self) -> Result<(Arc<Coll>, Expr)>;
    /// `Formula.closed_form`: `C*B`, summed term by term.
    fn hx_closed_form(&self, c: &[Expr], b: &[Expr]) -> Expr;
    /// `build_hypergeometric_formula(func)`: a formula whose basis is
    /// `func` and its contiguous functions.
    fn hx_build_formula(&self, func: &HyperFn) -> Result<HxFormula>;
    /// `_hyperexpand(func, z, ops0, z0, premult, prem, rewrite)`: an
    /// expression for `func(z)`, multiplied by `premult` (`a*z**prem`)
    /// before the operators `ops0` are applied.
    fn hx_expand(
        &self,
        func: &HyperFn,
        z: &Expr,
        ops0: &[Op],
        z0: &Expr,
        premult: &Expr,
        prem: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr>;
}

impl HyperexpandExpandContext for crate::Context {
    fn hx_coll(&self) -> Result<(Arc<Coll>, Expr)> {
        let lock = || COLLECTION.lock().unwrap_or_else(|e| e.into_inner());
        let found = lock()
            .iter()
            .find(|(ctx, _, _)| ctx.ptr_eq(self))
            .map(|(_, coll, x)| (coll.clone(), x.clone()));
        if let Some(v) = found {
            return Ok(v);
        }
        let coll = Arc::new(self.hx_collection()?);
        let x = self.dummy(Some("x"), &[], None)?;
        let mut cache = lock();
        if let Some((_, coll, x)) = cache.iter().find(|(ctx, _, _)| ctx.ptr_eq(self)) {
            return Ok((coll.clone(), x.clone()));
        }
        cache.push((self.clone(), coll.clone(), x.clone()));
        Ok((coll, x))
    }
    fn hx_closed_form(&self, c: &[Expr], b: &[Expr]) -> Expr {
        let mut s = self.zero();
        for (ci, bi) in c.iter().zip(b) {
            s = self.add_(vec![s, self.mul_(vec![ci.clone(), bi.clone()])]);
        }
        s
    }
    fn hx_build_formula(&self, func: &HyperFn) -> Result<HxFormula> {
        let z = self.dummy(Some("z"), &[], None)?;
        let one = self.one();
        let n_ap = func.ap.len();
        if n_ap > 0 {
            let (_, xx) = self.hx_coll()?;
            let mut af = Vec::new();
            for a in &func.ap {
                af.push(self.add_(vec![xx.clone(), a.clone()]));
            }
            let mut bf = Vec::new();
            for b in &func.bq {
                bf.push(self.sub_(&self.add_(vec![xx.clone(), b.clone()]), &one));
            }
            let expr = self.sub_(
                &self.mul_(vec![xx.clone(), self.mul_(bf)]),
                &self.mul_(vec![z.clone(), self.mul_(af)]),
            );
            let all =
                crate::ext::polys::polys().all_coeffs(self, &expr, std::slice::from_ref(&xx))?;
            let n = all.len() - 1;
            let mut basis = Vec::with_capacity(n);
            let mut m: Mat = vec![vec![self.zero(); n]; n];
            for k in 0..n {
                let a = self.add_(vec![func.ap[0].clone(), self.int(k as i64)]);
                let mut nap = vec![a.clone()];
                nap.extend_from_slice(&func.ap[1..]);
                basis.push(self.hyper_new(&nap, &func.bq, &z, true)?);
                if k + 1 < n {
                    m[k][k] = self.neg_(&a);
                    m[k][k + 1] = a;
                }
            }
            let mut c = vec![one.clone()];
            c.extend(std::iter::repeat_n(self.zero(), n - 1));
            let mat_mul = |p: &Mat, q: &Mat| -> Mat {
                let mut out = vec![vec![self.zero(); n]; n];
                for (i, row) in out.iter_mut().enumerate() {
                    for (j, o) in row.iter_mut().enumerate() {
                        *o = self.add_(
                            (0..n)
                                .map(|k| self.mul_(vec![p[i][k].clone(), q[k][j].clone()]))
                                .collect(),
                        );
                    }
                }
                out
            };
            let mut eye: Mat = vec![vec![self.zero(); n]; n];
            for (i, row) in eye.iter_mut().enumerate() {
                row[i] = one.clone();
            }
            let mut derivs = vec![eye];
            for k in 0..n {
                let next = mat_mul(&m, &derivs[k]);
                derivs.push(next);
            }
            let mut l = all.clone();
            l.reverse();
            let mut res = vec![self.zero(); n];
            for (k, ck) in l.iter().enumerate() {
                // C*derivs[k] is the first row of derivs[k]
                for (r, rr) in res.iter_mut().enumerate() {
                    let d = derivs[k][0][r].clone();
                    *rr = self.add_(vec![rr.clone(), self.mul_(vec![ck.clone(), d])]);
                }
            }
            for (k, ck) in res.iter().enumerate() {
                m[n - 1][k] = self.div_(
                    &self.div_(&self.neg_(ck), &derivs[n - 1][0][n - 1]),
                    &all[0],
                );
            }
            Ok(HxFormula {
                func: func.clone(),
                z,
                symbols: vec![],
                b: basis,
                c,
                m,
            })
        } else {
            let mut basis = Vec::new();
            let mut bq = func.bq.clone();
            for i in 0..bq.len() {
                basis.push(self.hyper_new(&[], &bq, &z, true)?);
                bq[i] = self.add_(vec![bq[i].clone(), one.clone()]);
            }
            basis.push(self.hyper_new(&[], &bq, &z, true)?);
            let n = basis.len();
            let mut c = vec![one.clone()];
            c.extend(std::iter::repeat_n(self.zero(), n - 1));
            let mut m: Mat = vec![vec![self.zero(); n]; n];
            m[0][n - 1] = self.div_(&z, &self.mul_(func.bq.clone()));
            for k in 1..n {
                m[k][k - 1] = func.bq[k - 1].clone();
                m[k][k] = self.neg_(&func.bq[k - 1]);
            }
            Ok(HxFormula {
                func: func.clone(),
                z,
                symbols: vec![],
                b: basis,
                c,
                m,
            })
        }
    }
    fn hx_expand(
        &self,
        func: &HyperFn,
        z: &Expr,
        ops0: &[Op],
        z0: &Expr,
        premult: &Expr,
        prem: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr> {
        if facts(z).zero() == Some(true) {
            return Ok(self.one());
        }
        let z = self.polarify(z, false)?;
        let rewrite = if rewrite == Rewrite::Default {
            Rewrite::NonRepSmall
        } else {
            rewrite
        };
        let (coll, x) = self.hx_coll()?;
        let zd = self.hx_zd(z0);
        let opts = crate::settings::SimplifyOpts::default();

        // An integral Float has the same rising factorial as the exact
        // integer. Normalize it before bucketing, choosing series ranges or
        // searching integer shifts (which cannot reach a Float structurally).
        let integral_float =
            |p: &Expr| matches!(p.as_number(), Some(Number::Float(f)) if f.is_integer_valued());
        let normalized;
        let func = if func.ap.iter().chain(&func.bq).any(integral_float) {
            let exact = |p: &Expr| -> Result<Expr> {
                if let Some(n @ Number::Float(f)) = p.as_number()
                    && f.is_integer_valued()
                {
                    return Ok(self.number(Number::Integer(n.truncated()?)));
                }
                Ok(p.clone())
            };
            normalized = HyperFn {
                ap: func.ap.iter().map(exact).collect::<Result<_>>()?,
                bq: func.bq.iter().map(exact).collect::<Result<_>>()?,
            };
            &normalized
        } else {
            func
        };
        let (mut func, mut ops) = self.hx_reduce_order(func, &x)?;

        // Now try polynomial cases
        if let Some(res) = self.hx_try_polynomial(&func, z0)? {
            let p = self.hx_apply_all(&[res], &ops, &zd)?.remove(0);
            let p = self.mul_(vec![p, premult.clone()]);
            let p = self.hx_apply_all(&[p], ops0, &zd)?.remove(0);
            let s = self.simplify(&p, opts)?;
            return Ok(self.unpolarify_(&self.subs_(&s, z0, &z)?));
        }

        // Try to recognise a shifted sum.
        let mut p = self.zero();
        if let Some((f2, nops, p2)) = self.hx_try_shifted(&func, z0, &x)? {
            func = f2;
            ops.extend(nops);
            p = p2;
        }

        // apply the plan for poly
        let p = self.hx_apply_all(&[p], &ops, &zd)?.remove(0);
        let p = self.mul_(vec![p, premult.clone()]);
        let p = self.hx_apply_all(&[p], ops0, &zd)?.remove(0);
        let p = self.simplify(&p, opts)?;
        let p = self.subs_(&p, z0, &z)?;

        // Try special expansions early.
        let zu = self.unpolarify_(&z);
        if (zu.is_one() || zu == self.int(-1)) && func.ap.len() == 2 && func.bq.len() == 1 {
            let f = self.hx_build_formula(&func)?;
            let r = self.hx_carryout_plan(&f, &ops, ops0, z0, &z, premult, prem, rewrite)?;
            let r = self.hx_replace_special(&r)?;
            if !has_hyper(&r) {
                return Ok(self.add_(vec![r, p]));
            }
        }

        // Try to find a formula in our collection
        let formula = match self.hx_lookup(&coll, &func)? {
            Some((ofunc, b, c, m)) => HxFormula {
                func: ofunc,
                z: coll.z.clone(),
                symbols: vec![],
                b,
                c,
                m,
            },
            // Now try a lerch phi formula
            None => match self.hx_try_lerchphi(&func)? {
                Some((b, c, m, fz)) => HxFormula {
                    func: func.clone(),
                    z: fz,
                    symbols: vec![],
                    b,
                    c,
                    m,
                },
                None => self.hx_build_formula(&func)?,
            },
        };

        // We need to find the operators that convert formula into func.
        ops.extend(self.hx_devise_plan(&func, &formula.func, z0, &x)?);

        // Now carry out the plan.
        let r = self.hx_carryout_plan(&formula, &ops, ops0, z0, &z, premult, prem, rewrite)?;
        let r = self.add_(vec![r, p]);
        let r = self.powdenest_polar(&r)?;
        self.hx_replace_special(&r)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandExpandContextInternal {
    /// `make_derivative_operator(M, z)` applied to the row `c`, with
    /// `prem*eye` added to `M`.
    fn hx_deriv_prem(&self, c: &[Expr], m: &Mat, prem: &Expr, z: &Expr) -> Result<Vec<Expr>>;
    /// `carryout_plan(f, ops)` of `_hyperexpand`.
    fn hx_carryout_plan(
        &self,
        f: &HxFormula,
        ops: &[Op],
        ops0: &[Op],
        z0: &Expr,
        z: &Expr,
        premult: &Expr,
        prem: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr>;
    /// `e.rewrite('nonrep')` (`nonrep`) or `e.rewrite('nonrepsmall')` of
    /// the `HyperRep` functions in `e`.
    fn hx_rewrite_rep(&self, e: &Expr, nonrep: bool) -> Result<Expr>;
    /// `e.replace(hyper, hyperexpand_special)`.
    fn hx_replace_special(&self, e: &Expr) -> Result<Expr>;
}

impl HyperexpandExpandContextInternal for crate::Context {
    fn hx_deriv_prem(&self, c: &[Expr], m: &Mat, prem: &Expr, z: &Expr) -> Result<Vec<Expr>> {
        if prem.is_zero() {
            return self.hx_deriv(c, m, z);
        }
        let mut m = m.clone();
        for (i, row) in m.iter_mut().enumerate() {
            row[i] = self.add_(vec![row[i].clone(), prem.clone()]);
        }
        self.hx_deriv(c, &m, z)
    }
    fn hx_carryout_plan(
        &self,
        f: &HxFormula,
        ops: &[Op],
        ops0: &[Op],
        z0: &Expr,
        z: &Expr,
        premult: &Expr,
        prem: &Expr,
        rewrite: Rewrite,
    ) -> Result<Expr> {
        let at = |e: &Expr| self.subs_(e, &f.z, z0);
        let c0 = f.c.iter().map(at).collect::<Result<Vec<_>>>()?;
        let m0 =
            f.m.iter()
                .map(|r| r.iter().map(at).collect::<Result<Vec<_>>>())
                .collect::<Result<Vec<_>>>()?;
        let zero = self.zero();
        let deriv = |v: &[Expr]| self.hx_deriv_prem(v, &m0, &zero, z0);
        let c = if premult.is_one()
            && ops0.is_empty()
            && let Some(row) = super::laurent::carry(self, &c0, &m0, ops, z0)?
        {
            row
        } else {
            self.hx_apply_all(&c0, ops, &deriv)?
        };
        let deriv0 = |v: &[Expr]| self.hx_deriv_prem(v, &m0, prem, z0);
        let mut c = self.hx_apply_all(&c, ops0, &deriv0)?;
        if premult.is_one() {
            c = c
                .iter()
                .map(|e| self.hx_simp(e, z0))
                .collect::<Result<Vec<_>>>()?;
        }
        let mut r = self.zero();
        for (ci, bi) in c.iter().zip(&f.b) {
            r = self.add_(vec![r, self.mul_(vec![ci.clone(), at(bi)?])]);
        }
        let r = self.mul_(vec![r, premult.clone()]);
        // Ei(z) - log(z) stands for an entire function, but Ei is real on the
        // negative axis, where log(z) has the imaginary part pi. Chi(z) jumps
        // with log(z).
        let on_sheet = crate::traverse::post_order(std::slice::from_ref(z))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(Func::ExpPolar, a) if !a[0].is_zero()))
            || crate::assume::ask(z, crate::assume::Fact::Polar) == Some(true)
            || facts(z).positive() == Some(true)
            || facts(z).extended_real() == Some(false);
        let r = if on_sheet {
            r
        } else {
            let ei = self.func_(Func::Ei, vec![z0.clone()]);
            let sum = self.add_(vec![
                self.func_(Func::Shi, vec![z0.clone()]),
                self.func_(Func::Chi, vec![z0.clone()]),
            ]);
            self.subs_(&r, &ei, &sum)?
        };
        let res = self.subs_(&r, z0, z)?;
        match rewrite {
            Rewrite::Off => Ok(res),
            Rewrite::NonRep => self.hx_rewrite_rep(&res, true),
            Rewrite::Default | Rewrite::NonRepSmall => self.hx_rewrite_rep(&res, false),
        }
    }
    fn hx_rewrite_rep(&self, e: &Expr, nonrep: bool) -> Result<Expr> {
        let heads = Rep::ALL
            .iter()
            .map(|r| Ok((*r, r.head()?)))
            .collect::<Result<Vec<_>>>()?;
        self.replace_bottom_up(e, &mut |n| {
            let Node::Apply(h, args) = n.node() else {
                return Ok(None);
            };
            let Some((rep, _)) = heads.iter().find(|(_, hh)| hh == h) else {
                return Ok(None);
            };
            let Some(last) = args.last() else {
                return Ok(None);
            };
            let (x, n) = self.extract_branch_factor(last, true);
            let integer = |n: &Expr| matches!(n.as_number(), Some(Number::Integer(_)));
            let minus = !integer(&n);
            let n = if minus {
                self.sub_(&n, &self.half())
            } else {
                n
            };
            // HyperRep.eval: all arguments but the last unpolarified
            let mut a: Vec<Expr> = args[..args.len() - 1]
                .iter()
                .map(|p| self.unpolarify_(p))
                .collect();
            a.push(x.clone());
            let small = self.hx_rep_small(*rep, &a, minus)?;
            if !nonrep {
                return Ok(Some(small));
            }
            let k = match n.as_number() {
                Some(Number::Integer(i)) => i.to_i64(),
                _ => None,
            }
            .ok_or_else(|| Error::Unsupported("a HyperRep at a symbolic branch".into()))?;
            let big = self.hx_rep_big(*rep, &a, minus, k)?;
            self.hyperrep_nonrep(&x, &small, &big).map(Some)
        })
    }
    fn hx_replace_special(&self, e: &Expr) -> Result<Expr> {
        if !has_hyper(e) {
            return Ok(e.clone());
        }
        self.replace_bottom_up(e, &mut |n| {
            let Node::Func(Func::Hyper, a) = n.node() else {
                return Ok(None);
            };
            let (ap, bq, z) = crate::build::hyper_node::hyper_parts(a);
            let zu = self.unpolarify_(z);
            self.hx_special_value(ap, bq, &zu)
        })
    }
}

//! `hyper`, `meijerg` (`sympy/functions/special/hyper.py`) and
//! `appellf1` (`sympy/functions/special/hyper.py`): `eval`, `fdiff`, the
//! chain rule of `TupleParametersBase` and the properties
//! (`radius_of_convergence`, `convergence_statement`, `eta`, `nu`).
//! Construction (`hyper_new`, `meijerg_new`, the `TupleArg`
//! parameters) is the kernel's, `crate::build::hyper_node`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
pub(crate) use crate::build::hyper_node::{hyper_parts, meijerg_parts};
// The old path of the printers' accessor (`core-peel` rewrites it).
use crate::assume::facts;
#[allow(unused_imports)]
pub(crate) use crate::build::hyper_node::tuple_items;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};

#[cfg(test)]
mod master_correction_tests {
    use crate::expr::Context;

    use crate::assume::Fact;

    #[test]
    fn symbolic_termination_requires_regular_lower_parameters() {
        let c = Context::new();
        let n = c
            .symbol_with("n", &[(Fact::Integer, true), (Fact::Positive, true)])
            .unwrap();
        let upper = c.sub_(&c.one(), &n);
        assert!(c.hyper_terminates_safely(std::slice::from_ref(&upper), &[]));
        assert!(c.hyper_terminates_safely(std::slice::from_ref(&upper), &[c.int(2)]));
        assert!(!c.hyper_terminates_safely(std::slice::from_ref(&upper), &[c.symbol("b")]));
        assert!(!c.hyper_terminates_safely(&[upper], &[c.int(-2)]));
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperContext {
    /// `hyper(...).radius_of_convergence`.
    fn hyper_radius_of_convergence(&self, e: &Expr) -> Result<Expr>;
    /// `hyper(...).convergence_statement`.
    fn hyper_convergence_statement(&self, e: &Expr) -> Result<Expr>;
    /// `hyper(...).eta`: `sum(ap) - sum(bq)`.
    fn hyper_eta(&self, e: &Expr) -> Expr;
    /// `meijerg(...).nu`: `sum(bq) - sum(ap)`.
    fn meijerg_nu(&self, e: &Expr) -> Expr;
    /// `meijerg(...).integrand(s)`: the Mellin-Barnes integrand.
    fn meijerg_integrand(&self, e: &Expr, s: &Expr) -> Result<Expr>;
}

impl HyperContext for crate::Context {
    fn hyper_radius_of_convergence(&self, e: &Expr) -> Result<Expr> {
        let (ap, bq, _) = hyper_parts(e.args());
        if self.hyper_terminates_safely(ap, bq) {
            return Ok(self.oo());
        }
        let nonpos_int =
            |a: &Expr| facts(a).integer() == Some(true) && facts(a).nonpositive() == Some(true);
        if ap.iter().chain(bq).any(nonpos_int) {
            let lit = |a: &&Expr| is_integer_lit(a) && nonpos_int(a);
            let mut aints: Vec<Expr> = ap.iter().filter(lit).cloned().collect();
            let bints: Vec<Expr> = bq.iter().filter(lit).cloned().collect();
            if aints.len() < bints.len() {
                return Ok(self.zero());
            }
            let mut popped = false;
            for b in &bints {
                let mut cancelled = false;
                while let Some(a) = aints.pop() {
                    if facts(&self.sub_(&a, b)).nonnegative() == Some(true) {
                        cancelled = true;
                        break;
                    }
                    popped = true;
                }
                if !cancelled {
                    return Ok(self.zero());
                }
            }
            if !aints.is_empty() || popped {
                return Ok(self.oo());
            }
        }
        Ok(if ap.len() == bq.len() + 1 {
            self.one()
        } else if ap.len() <= bq.len() {
            self.oo()
        } else {
            self.zero()
        })
    }
    fn hyper_convergence_statement(&self, e: &Expr) -> Result<Expr> {
        let r = self.hyper_radius_of_convergence(e)?;
        if r.is_zero() {
            return Ok(self.boolean(false));
        }
        if is_oo(&r) {
            return Ok(self.boolean(true));
        }
        let (ap, bq, z) = hyper_parts(e.args());
        let eta = self.sub_(&self.add_(ap.to_vec()), &self.add_(bq.to_vec()));
        let re = self.re_(&eta);
        // `abs(z)`: bounds are their own `__abs__`.
        let az = if crate::calculus::accumbounds::is_accum(z) {
            self.accum_abs(z)?
        } else {
            self.sf1(Func::Abs, z)
        };
        let rel = |k: Compound, a: &Expr, b: &Expr| self.relational(k, a, b);
        let (zero, one) = (self.zero(), self.one());
        let c1 = self.and_or(
            true,
            vec![
                rel(Compound::StrictLessThan, &re, &zero)?,
                rel(Compound::LessThan, &az, &one)?,
            ],
        )?;
        let c2 = self.and_or(
            true,
            vec![
                // `0 <= re(e)` is `re(e).__ge__(0)`
                rel(Compound::GreaterThan, &re, &zero)?,
                rel(Compound::StrictLessThan, &re, &one)?,
                rel(Compound::LessThan, &az, &one)?,
                rel(Compound::Unequality, z, &one)?,
            ],
        )?;
        let c3 = self.and_or(
            true,
            vec![
                rel(Compound::GreaterThan, &re, &one)?,
                rel(Compound::StrictLessThan, &az, &one)?,
            ],
        )?;
        self.and_or(false, vec![c1, c2, c3])
    }
    fn hyper_eta(&self, e: &Expr) -> Expr {
        let (ap, bq, _) = hyper_parts(e.args());
        self.sub_(&self.add_(ap.to_vec()), &self.add_(bq.to_vec()))
    }
    fn meijerg_nu(&self, e: &Expr) -> Expr {
        let [an, ao, bm, bo] = meijerg_parts(e.args());
        let ap: Vec<Expr> = an.iter().chain(ao).cloned().collect();
        let bq: Vec<Expr> = bm.iter().chain(bo).cloned().collect();
        self.sub_(&self.add_(bq), &self.add_(ap))
    }
    fn meijerg_integrand(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        self.check_all([e, s])?;
        let [an, ao, bm, bo] = meijerg_parts(e.args());
        let g = |x: Expr| self.sf1(Func::Gamma, &x);
        let one = self.one();
        let prod = |v: &[Expr], f: &dyn Fn(&Expr) -> Expr| -> Expr {
            self.mul_(v.iter().map(|x| g(f(x))).collect())
        };
        let num = self.mul_(vec![
            self.pow_(&e.args()[2], s),
            prod(bm, &|b| self.sub_(b, s)),
            prod(an, &|a| self.a2(&self.sub_(&one, a), s)),
        ]);
        let den1 = prod(bo, &|b| self.a2(&self.sub_(&one, b), s));
        let den2 = prod(ao, &|a| self.sub_(a, s));
        Ok(self.div_(&self.div_(&num, &den1), &den2))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperContextInternal {
    /// `hyper.eval(ap, bq, z)`.
    fn eval_hyper(&self, a: &[Expr]) -> Option<Expr>;
    /// `appellf1.eval(a, b1, b2, c, x, y)`.
    fn eval_appellf1(&self, a: &[Expr]) -> Option<Expr>;
    /// `fdiff` of `hyper`, `meijerg` and `appellf1` (with respect to the
    /// argument `z`; the parameters go through the chain rule).
    fn hyper_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    /// `TupleParametersBase._eval_derivative(s)` of `hyper` and `meijerg`:
    /// `None` gives `Derivative(self, s)`.
    fn tuple_params_derivative(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>>;
    /// `meijerg._diff_wrt_parameter(idx)` (`hyper` raises
    /// `ArgumentIndexError`): `None` where SymPy raises.
    fn meijerg_param_fdiff(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        idx: usize,
    ) -> Result<Option<Expr>>;
    /// `hyper` and `meijerg` have no `_eval_conjugate`.
    fn hyper_conjugate(&self, _f: Func, _a: &[Expr]) -> Option<Expr>;
}

impl HyperContextInternal for crate::Context {
    fn eval_hyper(&self, a: &[Expr]) -> Option<Expr> {
        let (ap, bq, z) = hyper_parts(a);
        // Nothing to do for most arguments, and the size of a large exact
        // number can take very long.
        let nan = matches!(
            z.node(),
            crate::expr::Node::Special(crate::expr::Special::NaN)
        );
        if !nan && self.unpolarify_(z) == *z {
            return None;
        }
        let small = if ap.len() <= bq.len() {
            true
        } else if ap.len() == bq.len() + 1 {
            // Source constructs Abs(z) <= 1, including Relational's
            // validation; asking the sign of 1-Abs(z) skips NaN errors.
            let abs = self.sf1(Func::Abs, z);
            match self.relational(crate::expr::Compound::LessThan, &abs, &self.one()) {
                Ok(condition) => condition == self.boolean(true),
                Err(error) => {
                    crate::build::func::raise_eval(error);
                    return None;
                }
            }
        } else {
            false
        };
        if small {
            let nz = self.unpolarify_(z);
            if *z != nz {
                return Some(self.func_(Func::Hyper, vec![a[0].clone(), a[1].clone(), nz]));
            }
        }
        None
    }
    fn eval_appellf1(&self, a: &[Expr]) -> Option<Expr> {
        let [a0, b1, b2, c, x, y] = a else {
            return None;
        };
        let key = |e: &Expr| crate::order::sort_key(e);
        if key(b1) > key(b2) {
            return Some(self.sfn(
                Func::Appellf1,
                &[
                    a0.clone(),
                    b2.clone(),
                    b1.clone(),
                    c.clone(),
                    y.clone(),
                    x.clone(),
                ],
            ));
        } else if b1 == b2 && key(x) > key(y) {
            return Some(self.sfn(
                Func::Appellf1,
                &[
                    a0.clone(),
                    b1.clone(),
                    b2.clone(),
                    c.clone(),
                    y.clone(),
                    x.clone(),
                ],
            ));
        }
        (x.is_zero() && y.is_zero()).then(|| self.one())
    }
    fn hyper_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        match f {
            Func::Hyper if i == 2 => {
                let (ap, bq, z) = hyper_parts(a);
                let nap = ap.iter().map(|x| self.a2(x, &self.one())).collect();
                let nbq = bq.iter().map(|x| self.a2(x, &self.one())).collect();
                let fac = self.div_(&self.mul_(ap.to_vec()), &self.mul_(bq.to_vec()));
                Some(self.m2(&fac, &self.hyper_(nap, nbq, z)))
            }
            Func::Meijerg if i == 2 => {
                let [an, ao, bm, bo] = meijerg_parts(a);
                let z = &a[2];
                if !an.is_empty() {
                    let mut na = an.to_vec();
                    na[0] = self.sub_(&na[0], &self.one());
                    let g = self.meijerg_new(&na, ao, bm, bo, z, true).ok()?;
                    let t = self.a2(&self.m2(&self.sub_(&an[0], &self.one()), e), &g);
                    Some(self.m2(&self.div_(&self.one(), z), &t))
                } else if !bm.is_empty() {
                    let mut nb = bm.to_vec();
                    nb[0] = self.a2(&nb[0], &self.one());
                    let g = self.meijerg_new(an, ao, &nb, bo, z, true).ok()?;
                    let t = self.sub_(&self.m2(&bm[0], e), &g);
                    Some(self.m2(&self.div_(&self.one(), z), &t))
                } else {
                    Some(self.zero())
                }
            }
            Func::Appellf1 if i == 4 || i == 5 => {
                let (a0, b1, b2, c, x, y) = (&a[0], &a[1], &a[2], &a[3], &a[4], &a[5]);
                let one = self.one();
                let p = |v: &Expr| self.a2(v, &one);
                let (coef, args) = if i == 4 {
                    (
                        self.div_(&self.m2(a0, b1), c),
                        [p(a0), p(b1), b2.clone(), p(c), x.clone(), y.clone()],
                    )
                } else {
                    (
                        self.div_(&self.m2(a0, b2), c),
                        [p(a0), b1.clone(), p(b2), p(c), x.clone(), y.clone()],
                    )
                };
                Some(self.m2(&coef, &self.sfn(Func::Appellf1, &args)))
            }
            _ => None,
        }
    }
    fn tuple_params_derivative(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>> {
        let has_s = |x: &Expr| crate::traverse::post_order(std::slice::from_ref(x)).contains(s);
        let mut res = self.zero();
        if has_s(&a[0]) || has_s(&a[1]) {
            let diffargs: Vec<Expr> = match f {
                Func::Hyper => {
                    let (ap, bq, _) = hyper_parts(a);
                    ap.iter().chain(bq).cloned().collect()
                }
                _ => {
                    let [an, ao, bm, bo] = meijerg_parts(a);
                    an.iter().chain(ao).chain(bm).chain(bo).cloned().collect()
                }
            };
            for (i, p) in diffargs.iter().enumerate() {
                let m = self.diff1(p, s)?;
                if !m.is_zero() {
                    let d = match self.meijerg_param_fdiff(e, f, a, i) {
                        Ok(Some(d)) => d,
                        Ok(None) | Err(Error::Unsupported(_)) => return Ok(None),
                        Err(err) => return Err(err),
                    };
                    res = self.a2(&res, &self.m2(&d, &m));
                }
            }
        }
        let Some(dz) = self.hyper_fdiff(e, f, a, 2) else {
            return Ok(None);
        };
        Ok(Some(self.a2(&res, &self.m2(&dz, &self.diff1(&a[2], s)?))))
    }
    fn meijerg_param_fdiff(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        idx: usize,
    ) -> Result<Option<Expr>> {
        if f != Func::Meijerg {
            return Ok(None);
        }
        let [an0, ap0, bm0, bq0] = meijerg_parts(a);
        let (mut an, mut ap, mut bm, mut bq) =
            (an0.to_vec(), ap0.to_vec(), bm0.to_vec(), bq0.to_vec());
        let mut idx = idx;
        if idx < an.len() {
            an.remove(idx);
        } else {
            idx -= an.len();
            if idx < ap.len() {
                ap.remove(idx);
            } else {
                idx -= ap.len();
                if idx < bm.len() {
                    bm.remove(idx);
                } else {
                    bq.remove(idx - bm.len());
                }
            }
        }
        let mut pairs1 = vec![];
        let mut pairs2 = vec![];
        for (l1, l2, pairs) in [
            (&mut an, &mut bq, &mut pairs1),
            (&mut ap, &mut bm, &mut pairs2),
        ] {
            while let Some(x) = l1.pop() {
                let mut found = None;
                for (i, y) in l2.iter().enumerate() {
                    let d = self.simplify(&self.sub_(&x, y), Default::default())?;
                    let m = self.func_(Func::Mod, vec![d, self.one()]);
                    if m.is_zero() {
                        found = Some(i);
                        break;
                    }
                }
                let Some(i) = found else {
                    return Err(Error::Unsupported(
                        "Derivative not expressible as G-function?".into(),
                    ));
                };
                let y = l2.remove(i);
                pairs.push((x, y));
            }
        }
        let z = &a[2];
        let mut res = self.m2(&self.log1(z), e);
        let push = |v: &[Expr], x: Expr| {
            let mut v = v.to_vec();
            v.push(x);
            v
        };
        for (x, y) in pairs1 {
            let (sign, n, base) = match as_int(&self.sub_(&x, &y)) {
                Some(n) if n < 0 => (-1, -n, x.clone()),
                Some(n) => (1, n, y.clone()),
                None => return Ok(None),
            };
            for k in 0..n {
                let g = self.meijerg_new(
                    &push(an0, self.add_(vec![base.clone(), self.int(k + 1)])),
                    ap0,
                    bm0,
                    &push(bq0, self.add_(vec![base.clone(), self.int(k)])),
                    z,
                    true,
                )?;
                res = self.sub_(&res, &self.m2(&self.int(sign), &g));
            }
        }
        for (x, y) in pairs2 {
            let (sign, n, base) = match as_int(&self.sub_(&y, &x)) {
                Some(n) if n < 0 => (-1, -n, y.clone()),
                Some(n) => (1, n, x.clone()),
                None => return Ok(None),
            };
            for k in 0..n {
                let g = self.meijerg_new(
                    an0,
                    &push(ap0, self.add_(vec![base.clone(), self.int(k + 1)])),
                    &push(bm0, self.add_(vec![base.clone(), self.int(k)])),
                    bq0,
                    z,
                    true,
                )?;
                res = self.sub_(&res, &self.m2(&self.int(sign), &g));
            }
        }
        Ok(Some(res))
    }
    fn hyper_conjugate(&self, _f: Func, _a: &[Expr]) -> Option<Expr> {
        None
    }
}

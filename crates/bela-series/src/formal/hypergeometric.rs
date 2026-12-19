//! The solution of a hypergeometric recurrence `Q(k)*a(k + m) =
//! P(k)*a(k)` for the coefficients of a formal power series
//! (`rsolve_hypergeometric` and its helpers).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::FpsSolution;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};

/// The `(formula, kterm)` pairs of `_compute_formula`.
type Sol = Vec<(Expr, Expr)>;

/// `(f, P, Q, m)`, transformed together.
type Problem = (Expr, Expr, Expr, i64);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalHypergeometricContext {
    /// `rsolve_hypergeometric(f, x, P, Q, k, m)`: the coefficient formula
    /// as a `Piecewise`, the independent terms and the start index.
    fn fps_rsolve_hypergeometric(
        &self,
        f: &Expr,
        x: &Expr,
        p: &Expr,
        q: &Expr,
        k: &Expr,
        m: i64,
    ) -> Result<Option<FpsSolution>>;
}

impl FormalHypergeometricContext for crate::Context {
    fn fps_rsolve_hypergeometric(
        &self,
        f: &Expr,
        x: &Expr,
        p: &Expr,
        q: &Expr,
        k: &Expr,
        m: i64,
    ) -> Result<Option<FpsSolution>> {
        let Some((sol_list, mut ind, mp)) = self.fps_rsolve_hyper_(f, x, p, q, k, m)? else {
            return Ok(None);
        };
        let mut sol_dict: Vec<(Expr, Expr)> = vec![];
        for (mut res, cond) in sol_list {
            let (mut j, mk) = self.as_coeff_add_number(&cond);
            let c = self.expr_coeff(&mk, k);
            if crate::assume::ask(&j, crate::assume::Fact::Integer) == Some(false) {
                let fr = self.func_(Func::Frac, vec![j.clone()]);
                res = self.mul_(vec![res, self.pow_(x, &fr)]);
                j = self.func_(Func::Floor, vec![j]);
            }
            res = self.subs(&res, k, &self.div_(&self.sub_(k, &j), &c))?;
            let lhs = self.func_(Func::Mod, vec![k.clone(), c.clone()]);
            let rhs = self.func_(Func::Mod, vec![j, c]);
            let cond = self.relational(Compound::Equality, &lhs, &rhs)?;
            match sol_dict.iter_mut().find(|(cd, _)| *cd == cond) {
                Some(slot) => slot.1 = self.add_(vec![slot.1.clone(), res]),
                None => sol_dict.push((cond, res)),
            }
        }
        let mut pairs: Vec<(Expr, Expr)> = sol_dict
            .into_iter()
            .map(|(cond, res)| (res, cond))
            .collect();
        pairs.push((self.zero(), self.boolean(true)));
        let sol = self.piecewise(pairs, true);
        let s = if mp == self.neg_oo() {
            self.zero()
        } else if crate::assume::ask(&mp, crate::assume::Fact::Integer) == Some(false) {
            self.func_(Func::Ceiling, vec![mp])
        } else {
            self.add_(vec![mp, self.one()])
        };
        let s =
            if self.rel_truth(&self.relational(Compound::StrictLessThan, &s, &self.zero())?)? {
                // ind += sum(sequence(sol*x**k, (k, s, -1)))
                let term = self.mul_(vec![sol.clone(), self.pow_(x, k)]);
                let limits = super::super::sequences::LimitsArg::Seq(vec![
                    k.clone(),
                    s.clone(),
                    self.int(-1),
                ]);
                let seq = self.seq_formula_new(&term, Some(&limits))?;
                let mut total = self.zero();
                let mut terms = super::super::sequences::SeqTerms::iter(self, &seq)?;
                while let Some(t) = terms.next_term()? {
                    total = self.add_(vec![total, t]);
                }
                ind = self.add_(vec![ind, total]);
                self.zero()
            } else {
                s
            };
        Ok(Some((sol, ind, s)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FormalHypergeometricContextInternal {
    /// `roots(p, k)`: the roots and their multiplicities, in SymPy's dict
    /// order.
    fn fps_roots(&self, p: &Expr, k: &Expr) -> Result<Vec<(Expr, usize)>>;
    /// `_transformation_a`: `f*x**(-shift)` and the shifted `P` and `Q`.
    fn fps_transform_a(&self, pr: Problem, x: &Expr, k: &Expr, shift: &Expr) -> Result<Problem>;
    /// `_transformation_c`: `f(x**scale)` and `P(k/scale)`, `Q(k/scale)`.
    fn fps_transform_c(&self, pr: Problem, x: &Expr, k: &Expr, scale: i64) -> Result<Problem>;
    /// `_transformation_e`: `f'` and the recurrence of its coefficients.
    fn fps_transform_e(&self, pr: Problem, x: &Expr, k: &Expr) -> Result<Problem>;
    /// `f.diff(x, i).limit(x, 0) / factorial(i)`.
    fn fps_taylor_coeff(&self, f: &Expr, x: &Expr, i: i64) -> Result<Expr>;
    /// `int(e)` of an integer expression (SymPy's `range` arguments).
    fn as_index(&self, e: &Expr) -> Result<i64>;
    /// `Mul(*[rf(-r, k)**mul for r, mul in roots(p, k).items()])`.
    fn fps_rf_product(&self, p: &Expr, k: &Expr) -> Result<Expr>;
    /// `_compute_formula(f, x, P, Q, k, m, k_max)`.
    fn fps_compute_formula(&self, pr: &Problem, x: &Expr, k: &Expr, k_max: i64) -> Result<Sol>;
    /// `_rsolve_hypergeometric(f, x, P, Q, k, m)`: the formulas, the
    /// independent terms and the highest power of `x` among them.
    fn fps_rsolve_hyper_(
        &self,
        f: &Expr,
        x: &Expr,
        p: &Expr,
        q: &Expr,
        k: &Expr,
        m: i64,
    ) -> Result<Option<(Sol, Expr, Expr)>>;
    /// `_apply_integrate(sol, x, k)`.
    fn fps_apply_integrate(&self, sol: Sol, k: &Expr) -> Result<Sol>;
}

impl FormalHypergeometricContextInternal for crate::Context {
    fn fps_roots(&self, p: &Expr, k: &Expr) -> Result<Vec<(Expr, usize)>> {
        Ok(
            match self.roots_expr(
                p,
                std::slice::from_ref(k),
                bela_polytools::roots::RootsOpts::default(),
            )? {
                Some(raw) => self.roots_merge(raw),
                None => vec![],
            },
        )
    }
    fn fps_transform_a(&self, pr: Problem, x: &Expr, k: &Expr, shift: &Expr) -> Result<Problem> {
        let (f, p, q, m) = pr;
        let f = self.mul_(vec![f, self.pow_(x, &self.neg_(shift))]);
        let ks = self.add_(vec![k.clone(), shift.clone()]);
        Ok((f, self.subs(&p, k, &ks)?, self.subs(&q, k, &ks)?, m))
    }
    fn fps_transform_c(&self, pr: Problem, x: &Expr, k: &Expr, scale: i64) -> Result<Problem> {
        let (f, p, q, m) = pr;
        let s = self.int(scale);
        let f = self.subs(&f, x, &self.pow_(x, &s))?;
        let ks = self.div_(k, &s);
        Ok((f, self.subs(&p, k, &ks)?, self.subs(&q, k, &ks)?, m * scale))
    }
    fn fps_transform_e(&self, pr: Problem, x: &Expr, k: &Expr) -> Result<Problem> {
        let (f, p, q, m) = pr;
        let f = self.diff1(&f, x)?;
        let k1 = self.add_(vec![k.clone(), self.one()]);
        let p = self.mul_(vec![
            self.subs(&p, k, &k1)?,
            self.add_(vec![k.clone(), self.int(m + 1)]),
        ]);
        let q = self.mul_(vec![self.subs(&q, k, &k1)?, k1]);
        Ok((f, p, q, m))
    }
    fn fps_taylor_coeff(&self, f: &Expr, x: &Expr, i: i64) -> Result<Expr> {
        let d = self.fps_diff(f, x, i as usize)?;
        let l = self.limit(&d, x, &self.zero(), "+")?;
        Ok(self.div_(&l, &self.func_(Func::Factorial, vec![self.int(i)])))
    }
    fn as_index(&self, e: &Expr) -> Result<i64> {
        e.as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
            .ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(e)
                ))
            })
    }
    fn fps_rf_product(&self, p: &Expr, k: &Expr) -> Result<Expr> {
        let mut factors = vec![];
        for (r, mul) in self.fps_roots(p, k)? {
            let rf = self.func_(Func::RisingFactorial, vec![self.neg_(&r), k.clone()]);
            factors.push(self.pow_(&rf, &self.int(mul as i64)));
        }
        Ok(self.mul_(factors))
    }
    fn fps_compute_formula(&self, pr: &Problem, x: &Expr, k: &Expr, k_max: i64) -> Result<Sol> {
        let (f, p, q, m) = pr;
        let mut sol = vec![];
        for i in k_max + 1..k_max + m + 1 {
            if i < 0 {
                continue;
            }
            let r = self.fps_taylor_coeff(f, x, i)?;
            if crate::assume::ask(&r, crate::assume::Fact::Zero) == Some(true) {
                continue;
            }
            let kterm = self.add_(vec![self.mul_(vec![self.int(*m), k.clone()]), self.int(i)]);
            let pk = self.subs(p, k, &kterm)?;
            let qk = self.subs(q, k, &kterm)?;
            let inv = self.div_(&self.one(), k);
            let c1 = self
                .leadterm(&self.subs(&pk, k, &inv)?, k, None, &self.zero())?
                .0;
            let c2 = self
                .leadterm(&self.subs(&qk, k, &inv)?, k, None, &self.zero())?
                .0;
            let mut res = self.mul_(vec![r, self.pow_(&self.div_(&self.neg_(&c1), &c2), k)]);
            res = self.mul_(vec![res, self.fps_rf_product(&pk, k)?]);
            res = self.div_(&res, &self.fps_rf_product(&qk, k)?);
            sol.push((res, kterm));
        }
        Ok(sol)
    }
    fn fps_rsolve_hyper_(
        &self,
        f: &Expr,
        x: &Expr,
        p: &Expr,
        q: &Expr,
        k: &Expr,
        m: i64,
    ) -> Result<Option<(Sol, Expr, Expr)>> {
        let proots = self.fps_roots(p, k)?;
        let qroots = self.fps_roots(q, k)?;
        let mut all_roots = proots.clone();
        for (r, mul) in qroots {
            match all_roots.iter_mut().find(|(a, _)| *a == r) {
                Some(slot) => slot.1 = mul,
                None => all_roots.push((r, mul)),
            }
        }
        let mut scale = crate::number::Integer::ONE;
        for (r, _) in &all_roots {
            if crate::assume::ask(r, crate::assume::Fact::Rational) == Some(true) {
                let d = self.as_numer_denom(r).1;
                if let Some(d) = d.as_number().and_then(|n| n.as_integer()) {
                    let g = scale.gcd(d);
                    scale = scale.mul(d).div_mod_floor(&g).0;
                }
            }
        }
        let scale = scale.to_i64().unwrap_or(1).abs().max(1);
        let pr = self.fps_transform_c((f.clone(), p.clone(), q.clone(), m), x, k, scale)?;
        let qroots = self.fps_roots(&pr.2, k)?;
        let k_min = if qroots.is_empty() {
            self.zero()
        } else {
            self.func_(Func::Min, qroots.iter().map(|(r, _)| r.clone()).collect())
        };
        let shift = self.add_(vec![k_min, self.int(pr.3)]);
        let pr = self.fps_transform_a(pr, x, k, &shift)?;
        let l = self.limit(
            &self.mul_(vec![x.clone(), pr.0.clone()]),
            x,
            &self.zero(),
            "+",
        )?;
        let is_limit = matches!(l.node(), Node::Compound(Compound::Limit, _));
        if !is_limit && !l.is_zero() {
            return Ok(None);
        }
        let qroots = self.fps_roots(&pr.2, k)?;
        let k_max = if qroots.is_empty() {
            self.zero()
        } else {
            self.func_(Func::Max, qroots.iter().map(|(r, _)| r.clone()).collect())
        };
        let k_max = self.as_index(&k_max)?;
        let (mut ind, mut mp) = (self.zero(), self.neg_oo());
        let shift_i = self.as_index(&shift)?;
        for i in 0..k_max + pr.3 + 1 {
            let r = self.fps_taylor_coeff(&pr.0, x, i)?;
            if crate::assume::ask(&r, crate::assume::Fact::Finite) == Some(false) {
                let old_f = pr.0.clone();
                let pr2 = self.fps_transform_a(pr.clone(), x, k, &self.int(i))?;
                let pr2 = self.fps_transform_e(pr2, x, k)?;
                let Some((sol, ind2, mp2)) =
                    self.fps_rsolve_hyper_(&pr2.0, x, &pr2.1, &pr2.2, k, pr2.3)?
                else {
                    return Err(Error::Type(
                        "cannot unpack non-iterable NoneType object".into(),
                    ));
                };
                let sol = self.fps_apply_integrate(sol, k)?;
                let sol: Sol = sol
                    .into_iter()
                    .map(|(res, c)| (res, self.add_(vec![c, self.int(i)])))
                    .collect();
                let mut ind2 = self.integrate_x(&ind2, x)?;
                let c = self.limit(&self.sub_(&old_f, &ind2), x, &self.zero(), "+")?;
                ind2 = self.add_(vec![ind2, c]);
                let mp2 = self.add_(vec![mp2, self.one()]);
                return Ok(Some((sol, ind2, mp2)));
            } else if crate::truthy(&r) {
                let xp = self.pow_(x, &self.int(i + shift_i));
                ind = self.add_(vec![ind, self.mul_(vec![r, xp])]);
                let pow_x = self.rational(i + shift_i, scale)?;
                if self.rel_truth(&self.relational(Compound::StrictGreaterThan, &pow_x, &mp)?)? {
                    mp = pow_x;
                }
            }
        }
        let ind = self.subs(&ind, x, &self.pow_(x, &self.rational(1, scale)?))?;
        let sol = self.fps_compute_formula(&pr, x, k, k_max)?;
        let sol: Sol = sol
            .into_iter()
            .map(|(res, c)| (res, self.add_(vec![c, shift.clone()])))
            .collect();
        let s = self.int(scale);
        let sol: Sol = sol
            .into_iter()
            .map(|(res, c)| (res, self.div_(&c, &s)))
            .collect();
        Ok(Some((sol, ind, mp)))
    }
    fn fps_apply_integrate(&self, sol: Sol, k: &Expr) -> Result<Sol> {
        sol.into_iter()
            .map(|(res, cond)| {
                let c1 = self.add_(vec![cond.clone(), self.one()]);
                let (_, rest) = self.as_coeff_add_number(&cond);
                let ck = self.expr_coeff(&rest, k);
                Ok((self.div_(&res, &self.mul_(vec![c1.clone(), ck])), c1))
            })
            .collect()
    }
}

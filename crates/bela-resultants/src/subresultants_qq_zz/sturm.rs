//! The Sturmian and Euclidean remainder sequences (Pell-Gordon's,
//! Akritas-Malaschonok-Vigklas's and the plain ones over `Q[x]`) and the
//! resultants by remainders (`res_q`, `res_z`).
//!
//! The degrees are SymPy's (`Integer` or `-oo`), so that an early zero
//! remainder gives the `nan` SymPy drops at the end.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Start, pop_nan_or_zero};
use crate::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SubresultantsQqZzSturmContext {
    /// `sturm_pg(p, q, x, method)`: Pell-Gordon's Sturmian sequence,
    /// `method` 0 with the leading coefficients' factor (the modified
    /// subresultants) or 1 without (the subresultants).
    fn sturm_pg(&self, p: &Expr, q: &Expr, x: &Expr, method: i64) -> Result<Vec<Expr>>;
    /// `sturm_q(p, q, x)`: the Sturmian sequence over `Q[x]`.
    fn sturm_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `euclid_q(p, q, x)`: the Euclidean sequence over `Q[x]`.
    fn euclid_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `sturm_amv(p, q, x, method)`: the Sturmian sequence from
    /// `euclid_amv`.
    fn sturm_amv(&self, p: &Expr, q: &Expr, x: &Expr, method: i64) -> Result<Vec<Expr>>;
    /// `euclid_pg(p, q, x)`: the Euclidean sequence from `sturm_pg`.
    fn euclid_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `euclid_amv(f, g, x)`: the Euclidean sequence by `rem_z`.
    fn euclid_amv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `res_q(f, g, x)`: the resultant by remainders over `Q[x]`.
    fn res_q(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr>;
    /// `None` denotes the literal zero returned when the first remainder
    /// vanishes, as opposed to a symbolic zero formed by multiplication.
    fn res_q_with_literal_zero(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `res_z(f, g, x)`: the resultant by pseudo-remainders over `Z[x]`.
    fn res_z(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr>;
    /// `sign_seq(poly_seq, x)`: the signs of the leading coefficients.
    fn sign_seq(&self, poly_seq: &[Expr], x: &Expr) -> Result<Vec<Expr>>;
}

impl SubresultantsQqZzSturmContext for crate::Context {
    fn sturm_pg(&self, p: &Expr, q: &Expr, x: &Expr, method: i64) -> Result<Vec<Expr>> {
        let (p, q, d0, d1, flag) = match self.signed_start(p, q, x)? {
            Err(v) => return Ok(v),
            Ok(s) => s,
        };
        let (d0, d1) = (self.int(d0), self.int(d1));
        let lcf = self.pow_(&self.sr_lc(&p, Some(x))?, &self.sub_(&d0, &d1));
        let (mut a0, mut a1) = (p, q);
        let mut seq = vec![a0.clone(), a1.clone()];
        let mut del0 = self.sub_(&d0, &d1);
        let mut rho1 = self.sr_lc(&a1, Some(x))?;
        let mut exp_deg = self.sub_(&d1, &self.one());
        let mut a2 = self.qq_rem(&a0, &a1, true)?;
        let mut rho2 = self.sr_lc(&a2, Some(x))?;
        let mut d1 = d1;
        let mut d2 = self.sr_deg(&a2, x)?;
        let mut deg_diff_new = self.sub_(&exp_deg, &d2);
        let mut del1 = self.sub_(&d1, &d2);
        let mut mul_fac_old = self.pow_(
            &rho1,
            &self.sub_(&self.add_(vec![del0.clone(), del1.clone()]), &deg_diff_new),
        );
        let term = |a2: &Expr, mul_fac: &Expr| -> Result<Expr> {
            let base = self.mul_(vec![a2.clone(), self.sr_abs(mul_fac)]);
            self.sr_simplify(&if method == 0 {
                self.mul_(vec![lcf.clone(), base])
            } else {
                base
            })
        };
        seq.push(term(&a2, &mul_fac_old)?);
        let mut deg_diff_old = deg_diff_new;
        while self.sr_gt(&d2, &self.zero()) {
            (a0, a1, d1) = (a1, a2, d2);
            del0 = del1;
            exp_deg = self.sub_(&d1, &self.one());
            a2 = self.qq_rem(&a0, &a1, true)?;
            let rho3 = self.sr_lc(&a2, Some(x))?;
            d2 = self.sr_deg(&a2, x)?;
            deg_diff_new = self.sub_(&exp_deg, &d2);
            del1 = self.sub_(&d1, &d2);
            let expo_old = deg_diff_old;
            let expo_new = self.sub_(&self.add_(vec![del0.clone(), del1.clone()]), &deg_diff_new);
            let mul_fac_new = self.mul_(vec![
                self.pow_(&rho2, &expo_new),
                self.pow_(&rho1, &expo_old),
                mul_fac_old,
            ]);
            deg_diff_old = deg_diff_new;
            mul_fac_old = mul_fac_new;
            (rho1, rho2) = (rho2, rho3);
            seq.push(term(&a2, &mul_fac_old)?);
        }
        if flag {
            seq = self.sr_negate_all(&seq);
        }
        pop_nan_or_zero(self, &mut seq);
        Ok(seq)
    }
    fn sturm_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        self.q_sequence(p, q, x, true)
    }
    fn euclid_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        self.q_sequence(p, q, x, false)
    }
    fn sturm_amv(&self, p: &Expr, q: &Expr, x: &Expr, method: i64) -> Result<Vec<Expr>> {
        let prs = self.euclid_amv(p, q, x)?;
        if prs.is_empty() || prs.len() == 2 {
            return Ok(prs);
        }
        let d = self.sub_(&self.sr_deg(&prs[0], x)?, &self.sr_deg(&prs[1], x)?);
        let lcf = self.sr_abs(&self.pow_(&self.sr_lc(&prs[0], None)?, &d));
        let seq = self.alternate_pairs(&prs);
        if method == 0 && self.sr_gt(&lcf, &self.one()) {
            let mut aux = vec![seq[0].clone(), seq[1].clone()];
            for s in &seq[2..prs.len()] {
                aux.push(self.sr_simplify(&self.mul_(vec![s.clone(), lcf.clone()]))?);
            }
            return Ok(aux);
        }
        Ok(seq)
    }
    fn euclid_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let prs = self.sturm_pg(p, q, x, 1)?;
        if prs.is_empty() || prs.len() == 2 {
            return Ok(prs);
        }
        Ok(self.alternate_pairs(&prs))
    }
    fn euclid_amv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, _, _) = match self.sr_start(f, g, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, d0, d1) => (f, g, d0, d1),
        };
        let (mut a0, mut a1) = (f, g);
        let mut seq = vec![a0.clone(), a1.clone()];
        let mut deg_dif_p1 = self.add_(vec![
            self.sub_(&self.sr_deg(&a0, x)?, &self.sr_deg(&a1, x)?),
            self.one(),
        ]);
        let mut c = self.int(-1);
        let neg_one = self.int(-1);
        let mut a2 = self.div_(
            &self.rem_z(&a0, &a1, x)?,
            &self.sr_abs(&self.pow_(&neg_one, &deg_dif_p1)),
        );
        seq.push(a2.clone());
        let mut d2 = self.sr_deg(&a2, x)?;
        while !self.is_lt(&d2, &self.one()).unwrap_or(true) {
            (a0, a1) = (a1, a2);
            let sigma0 = self.neg_(&self.sr_lc(&a0, None)?);
            c = self.div_(
                &self.pow_(&sigma0, &self.sub_(&deg_dif_p1, &self.one())),
                &self.pow_(&c, &self.sub_(&deg_dif_p1, &self.int(2))),
            );
            deg_dif_p1 = self.add_(vec![self.sub_(&self.sr_deg(&a0, x)?, &d2), self.one()]);
            let den = self.sr_abs(&self.mul_(vec![
                self.pow_(&c, &self.sub_(&deg_dif_p1, &self.one())),
                sigma0,
            ]));
            a2 = self.div_(&self.rem_z(&a0, &a1, x)?, &den);
            seq.push(a2.clone());
            d2 = self.sr_deg(&a2, x)?;
        }
        pop_nan_or_zero(self, &mut seq);
        Ok(seq)
    }
    fn res_q(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr> {
        Ok(self
            .res_q_with_literal_zero(f, g, x)?
            .unwrap_or_else(|| self.zero()))
    }
    fn res_q_with_literal_zero(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let m = self.sr_deg(f, x)?;
        let n = self.sr_deg(g, x)?;
        if self.is_lt(&m, &n) == Some(true) {
            let s = self.pow_(&self.int(-1), &self.mul_(vec![m, n]));
            return Ok(Some(self.mul_(vec![s, self.res_q(g, f, x)?])));
        }
        if n.is_zero() {
            return Ok(Some(self.pow_(g, &m)));
        }
        let r = self.sr_rem(f, g, Some(x), false)?;
        if r.is_zero() {
            return Ok(None);
        }
        let s = self.sr_deg(&r, x)?;
        let l = self.sr_lc(g, Some(x))?;
        let sign = self.pow_(&self.int(-1), &self.mul_(vec![m.clone(), n]));
        Ok(Some(self.mul_(vec![
            sign,
            self.pow_(&l, &self.sub_(&m, &s)),
            self.res_q(g, &r, x)?,
        ])))
    }
    fn res_z(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Expr> {
        let m = self.sr_deg(f, x)?;
        let n = self.sr_deg(g, x)?;
        if self.is_lt(&m, &n) == Some(true) {
            let s = self.pow_(&self.int(-1), &self.mul_(vec![m, n]));
            return Ok(self.mul_(vec![s, self.res_z(g, f, x)?]));
        }
        if n.is_zero() {
            return Ok(self.pow_(g, &m));
        }
        let r = self.sr_prem(f, g, x)?;
        if r.is_zero() {
            return Ok(self.zero());
        }
        let delta = self.add_(vec![self.sub_(&m, &n), self.one()]);
        let sign = self.pow_(&self.int(-1), &self.mul_(vec![m.clone(), n.clone()]));
        let w = self.mul_(vec![sign, self.res_z(g, &r, x)?]);
        let s = self.sr_deg(&r, x)?;
        let l = self.sr_lc(g, Some(x))?;
        let k = self.add_(vec![self.sub_(&self.mul_(vec![delta, n]), &m), s]);
        self.sr_quo(&w, &self.pow_(&l, &k), std::slice::from_ref(x))
    }
    fn sign_seq(&self, poly_seq: &[Expr], x: &Expr) -> Result<Vec<Expr>> {
        poly_seq
            .iter()
            .map(|p| Ok(self.sr_sign(&self.sr_lc(p, Some(x))?)))
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubresultantsQqZzSturmContextInternal {
    /// `degree(f, x)` as SymPy gives it (`Integer` or `-oo`).
    fn sr_deg(&self, f: &Expr, x: &Expr) -> Result<Expr>;
    /// `a > b` for degrees.
    fn sr_gt(&self, a: &Expr, b: &Expr) -> bool;
    /// `-rem(a0, a1, domain=QQ)` (`negate`) or `rem(a0, a1, domain=QQ)`.
    fn qq_rem(&self, a0: &Expr, a1: &Expr, negate: bool) -> Result<Expr>;
    /// The start of the sequences with a sign flag: `(p, q, d0, d1, flag)`
    /// with `p`'s leading coefficient made positive.
    #[allow(clippy::type_complexity)]
    fn signed_start(
        &self,
        p: &Expr,
        q: &Expr,
        x: &Expr,
    ) -> Result<Result<(Expr, Expr, i64, i64, bool), Vec<Expr>>>;
    /// The remainder sequences over `Q[x]`: `-rem` (`sturm_q`) or `rem`
    /// (`euclid_q`).
    fn q_sequence(&self, p: &Expr, q: &Expr, x: &Expr, negate: bool) -> Result<Vec<Expr>>;
    /// The signs `-, -, +, +, -, -, ...` applied from the third element on.
    fn alternate_pairs(&self, prs: &[Expr]) -> Vec<Expr>;
}

impl SubresultantsQqZzSturmContextInternal for crate::Context {
    fn sr_deg(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        Ok(self.sr_deg_expr(self.sr_degree(f, x)?))
    }
    fn sr_gt(&self, a: &Expr, b: &Expr) -> bool {
        self.is_lt(b, a) == Some(true)
    }
    fn qq_rem(&self, a0: &Expr, a1: &Expr, negate: bool) -> Result<Expr> {
        let r = self.sr_rem(a0, a1, None, true)?;
        Ok(if negate { self.neg_(&r) } else { r })
    }
    #[allow(clippy::type_complexity)]
    fn signed_start(
        &self,
        p: &Expr,
        q: &Expr,
        x: &Expr,
    ) -> Result<Result<(Expr, Expr, i64, i64, bool), Vec<Expr>>> {
        let (p, q, d0, d1) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(Err(v)),
            Start::Go(p, q, d0, d1) => (p, q, d0, d1),
        };
        if self.sr_negative(&self.sr_lc(&p, Some(x))?)? {
            return Ok(Ok((self.neg_(&p), self.neg_(&q), d0, d1, true)));
        }
        Ok(Ok((p, q, d0, d1, false)))
    }
    fn q_sequence(&self, p: &Expr, q: &Expr, x: &Expr, negate: bool) -> Result<Vec<Expr>> {
        let (p, q, _, _, flag) = match self.signed_start(p, q, x)? {
            Err(v) => return Ok(v),
            Ok(s) => s,
        };
        let (mut a0, mut a1) = (p, q);
        let mut seq = vec![a0.clone(), a1.clone()];
        let mut a2 = self.qq_rem(&a0, &a1, negate)?;
        let mut d2 = self.sr_deg(&a2, x)?;
        seq.push(a2.clone());
        while self.sr_gt(&d2, &self.zero()) {
            (a0, a1) = (a1, a2);
            a2 = self.qq_rem(&a0, &a1, negate)?;
            d2 = self.sr_deg(&a2, x)?;
            seq.push(a2.clone());
        }
        if flag {
            seq = self.sr_negate_all(&seq);
        }
        pop_nan_or_zero(self, &mut seq);
        Ok(seq)
    }
    fn alternate_pairs(&self, prs: &[Expr]) -> Vec<Expr> {
        let mut out = vec![prs[0].clone(), prs[1].clone()];
        let mut negate = true;
        let mut i = 2;
        while i < prs.len() {
            for _ in 0..2 {
                if i == prs.len() {
                    break;
                }
                out.push(if negate {
                    self.neg_(&prs[i])
                } else {
                    prs[i].clone()
                });
                i += 1;
            }
            negate = !negate;
        }
        out
    }
}

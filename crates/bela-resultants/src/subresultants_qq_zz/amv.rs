//! The subresultant sequences from remainders, with the signs of the
//! subresultants worked out from the degrees (Pell-Gordon's and
//! Akritas-Malaschonok-Vigklas's), and the remainders `rem_z`, `quo_z`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Start, pop_nan_or_zero};
use crate::Result;
use crate::expr::Expr;

/// Lineage of an AMV sequence item at the caller boundary. Its first two
/// entries retain the input objects, while remainders are new expressions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubresultantItem {
    FirstInput,
    SecondInput,
    Computed(Expr),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SubresultantsQqZzAmvContext {
    /// `rem_z(p, q, x)`: `rem(Abs(LC(q))**delta * p, q, x)` for univariate
    /// polynomials in `x`, else `prem(p, q, x)`.
    fn rem_z(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr>;
    /// `quo_z(p, q, x)`.
    fn quo_z(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr>;
    /// `compute_sign(base, expo)`: the sign of `base**expo`.
    fn compute_sign(&self, base: &Expr, expo: i64) -> Expr;
    /// `modified_subresultants_pg(p, q, x)`: Pell-Gordon's modified
    /// subresultant sequence.
    fn modified_subresultants_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `subresultants_pg(p, q, x)`.
    fn subresultants_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `modified_subresultants_amv(p, q, x)`.
    fn modified_subresultants_amv(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `subresultants_amv_q(p, q, x)`: the subresultants from the
    /// remainders over `Q[x]`.
    fn subresultants_amv_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `subresultants_amv(f, g, x)`: the subresultants from `rem_z` with
    /// the signs worked out by `compute_sign`.
    fn subresultants_amv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>>;

    /// AMV's original-input prefix plus its computed remainder expressions.
    fn subresultants_amv_items(
        &self,
        f: &Expr,
        g: &Expr,
        x: &Expr,
    ) -> Result<Vec<SubresultantItem>> {
        let sequence = self.subresultants_amv(f, g, x)?;
        // The kernel clones the two inputs, swapping only for unequal
        // degrees. Equal expressions therefore always retain input order,
        // even when their caller-side representations differ (0 vs S.Zero).
        let first_is_f = sequence.first() == Some(f);
        Ok(sequence
            .into_iter()
            .enumerate()
            .map(|(index, expression)| match (index, first_is_f) {
                (0, true) | (1, false) => SubresultantItem::FirstInput,
                (0, false) | (1, true) => SubresultantItem::SecondInput,
                _ => SubresultantItem::Computed(expression),
            })
            .collect())
    }
}

impl SubresultantsQqZzAmvContext for crate::Context {
    fn rem_z(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr> {
        match self.z_scaled(p, q, x)? {
            Some(scaled) => self.sr_rem(&scaled, q, Some(x), false),
            None => self.sr_prem(p, q, x),
        }
    }
    fn quo_z(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr> {
        match self.z_scaled(p, q, x)? {
            Some(scaled) => self.sr_quo(&scaled, q, std::slice::from_ref(x)),
            None => self.sr_pquo(p, q, x),
        }
    }
    fn compute_sign(&self, base: &Expr, expo: i64) -> Expr {
        let sb = self.sr_sign(base);
        if sb.is_one() {
            return self.one();
        }
        if expo.rem_euclid(2) == 0 {
            self.neg_(&sb)
        } else {
            sb
        }
    }
    fn modified_subresultants_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (p, q, d0, d1) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(p, q, d0, d1) => (p, q, self.int(d0), self.int(d1)),
        };
        let mut u_list: Vec<Expr> = vec![];
        let mut subres = vec![p.clone(), q.clone()];
        let (mut a0, mut a1) = (p.clone(), q);
        let del0 = self.sub_(&d0, &d1);
        let degdif = del0.clone();
        let rho_1 = self.sr_lc(&a0, None)?;
        let rho_minus_1 = self.sr_sign(&self.sr_lc(&a0, Some(x))?);
        let mut rho1 = self.sr_lc(&a1, Some(x))?;
        let mut rho_list = vec![self.sr_sign(&rho1)];
        let mut p_list = vec![del0.clone()];
        u_list.push(self.sum_to(&p_list[0])?);
        let mut v = self.add_(p_list.clone());
        let exp_deg = self.sub_(&d1, &self.one());
        let mut a2 = self.neg_(&self.sr_rem(&a0, &a1, None, true)?);
        if a2.is_zero() {
            return Ok(subres);
        }
        let mut rho2 = self.sr_lc(&a2, Some(x))?;
        let mut d2 = self.sr_deg(&a2, x)?;
        let mut deg_diff_new = self.sub_(&exp_deg, &d2);
        let mut del1 = self.sub_(&d1, &d2);
        let mut mul_fac_old = self.pow_(
            &rho1,
            &self.sub_(&self.add_(vec![del0.clone(), del1.clone()]), &deg_diff_new),
        );
        p_list.push(self.add_(vec![self.one(), deg_diff_new.clone()]));
        let push = |subres: &mut Vec<Expr>,
                    u_list: &[Expr],
                    v: &Expr,
                    rho_list: &[Expr],
                    p_list: &[Expr],
                    deg_diff_new: &Expr,
                    a2: &Expr,
                    mul_fac_old: &Expr|
         -> Result<()> {
            let mut num = self.one();
            for u in u_list {
                num = self.mul_(vec![num, self.pow_(&self.int(-1), u)]);
            }
            num = self.mul_(vec![num, self.pow_(&self.int(-1), v)]);
            let den = self.pg_den(rho_list, p_list, &rho_minus_1, deg_diff_new);
            let t = self.sr_simplify(&self.mul_(vec![
                self.pow_(&rho_1, &degdif),
                a2.clone(),
                self.sr_abs(mul_fac_old),
            ]))?;
            subres.push(if self.sign_positive(&num, &den)? {
                t
            } else {
                self.neg_(&t)
            });
            Ok(())
        };
        push(
            &mut subres,
            &u_list,
            &v,
            &rho_list,
            &p_list,
            &deg_diff_new,
            &a2,
            &mul_fac_old,
        )?;
        rho_list.push(self.sr_sign(&rho2));
        u_list.push(self.sum_to(p_list.last().unwrap())?);
        v = self.add_(p_list.clone());
        let mut deg_diff_old = deg_diff_new.clone();
        while self.sr_gt(&d2, &self.zero()) {
            (a0, a1) = (a1, a2);
            let d1 = d2;
            let del0 = del1;
            let exp_deg = self.sub_(&d1, &self.one());
            a2 = self.neg_(&self.sr_rem(&a0, &a1, None, true)?);
            if a2.is_zero() {
                break;
            }
            let rho3 = self.sr_lc(&a2, Some(x))?;
            d2 = self.sr_deg(&a2, x)?;
            deg_diff_new = self.sub_(&exp_deg, &d2);
            del1 = self.sub_(&d1, &d2);
            let expo_old = deg_diff_old;
            let expo_new = self.sub_(&self.add_(vec![del0, del1.clone()]), &deg_diff_new);
            let mul_fac_new = self.mul_(vec![
                self.pow_(&rho2, &expo_new),
                self.pow_(&rho1, &expo_old),
                mul_fac_old,
            ]);
            deg_diff_old = deg_diff_new.clone();
            mul_fac_old = mul_fac_new;
            (rho1, rho2) = (rho2, rho3);
            p_list.push(self.add_(vec![self.one(), deg_diff_new.clone()]));
            push(
                &mut subres,
                &u_list,
                &v,
                &rho_list,
                &p_list,
                &deg_diff_new,
                &a2,
                &mul_fac_old,
            )?;
            rho_list.push(self.sr_sign(&rho2));
            u_list.push(self.sum_to(p_list.last().unwrap())?);
            v = self.add_(p_list.clone());
        }
        pop_nan_or_zero(self, &mut subres);
        if self.sr_negative(&self.sr_lc(&p, None)?)? {
            let mut aux = vec![subres[0].clone(), subres[1].clone()];
            for s in &subres[2..] {
                aux.push(self.sr_simplify(&self.neg_(s))?);
            }
            subres = aux;
        }
        Ok(subres)
    }
    fn subresultants_pg(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let lst = self.modified_subresultants_pg(p, q, x)?;
        self.rescale_sequence(lst, x, false)
    }
    fn modified_subresultants_amv(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let lst = self.subresultants_amv(p, q, x)?;
        self.rescale_sequence(lst, x, true)
    }
    fn subresultants_amv_q(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (p, q, d0, d1) = match self.sr_start(p, q, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(p, q, d0, d1) => (p, q, d0, d1),
        };
        let (mut i, mut s) = (0i64, 0i64);
        let mut p_odd_index_sum = self.zero();
        let mut subres = vec![p.clone(), q.clone()];
        let (mut a0, mut a1) = (p, q);
        let mut sigma1 = self.sr_lc(&a1, Some(x))?;
        let mut p0 = self.int(d0 - d1);
        if (d0 - d1).rem_euclid(2) == 1 {
            s += 1;
        }
        let mut phi = self.int((s + 1).div_euclid(2));
        let mut mul_fac = self.one();
        let mut d1 = self.int(d1);
        let mut d2 = d1.clone();
        let mut sigma2 = self.zero();
        while self.sr_gt(&d2, &self.zero()) {
            i += 1;
            let a2 = self.sr_rem(&a0, &a1, None, true)?;
            if i == 1 {
                sigma2 = self.sr_lc(&a2, Some(x))?;
            } else {
                let sigma3 = self.sr_lc(&a2, Some(x))?;
                (sigma1, sigma2) = (sigma2, sigma3);
            }
            d2 = self.sr_deg(&a2, x)?;
            let p1 = self.sub_(&d1, &d2);
            let psi = self.add_(vec![self.int(i), phi.clone(), p_odd_index_sum.clone()]);
            mul_fac = self.mul_(vec![
                self.pow_(&sigma1, &self.add_(vec![p0.clone(), self.one()])),
                mul_fac,
            ]);
            let num = self.pow_(&self.int(-1), &psi);
            let den = self.sr_sign(&mul_fac);
            let t = self
                .sr_simplify(&self.expand_(&self.mul_(vec![a2.clone(), self.sr_abs(&mul_fac)])))?;
            subres.push(if self.sign_positive(&num, &den)? {
                t
            } else {
                self.neg_(&t)
            });
            let p1m1 = self.sub_(&p1, &self.one());
            if self.sr_positive(&p1m1)? {
                mul_fac = self.mul_(vec![mul_fac, self.pow_(&sigma1, &p1m1)]);
            }
            (a0, a1, d1) = (a1, a2, d2.clone());
            p0 = p1;
            if self.is_odd_expr(&p0) {
                s += 1;
            }
            phi = self.int((s + 1).div_euclid(2));
            if i % 2 == 1 {
                p_odd_index_sum = self.add_(vec![p_odd_index_sum, p0.clone()]);
            }
        }
        let _ = sigma2;
        pop_nan_or_zero(self, &mut subres);
        Ok(subres)
    }
    fn subresultants_amv(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let (f, g, _, d1) = match self.sr_start(f, g, x)? {
            Start::Done(v) => return Ok(v),
            Start::Go(f, g, d0, d1) => (f, g, d0, d1),
        };
        let (mut a0, mut a1) = (f, g);
        let mut subres = vec![a0.clone(), a1.clone()];
        let mut deg_dif_p1 = self.add_(vec![
            self.sub_(&self.sr_deg(&a0, x)?, &self.sr_deg(&a1, x)?),
            self.one(),
        ]);
        let mut c = self.int(-1);
        let mut sigma1 = self.sr_lc(&a1, Some(x))?;
        let (mut i, mut s) = (0i64, 0i64);
        let mut p_odd_index_sum = self.zero();
        let mut p0 = self.sub_(&deg_dif_p1, &self.one());
        if self.is_odd_expr(&p0) {
            s += 1;
        }
        let mut phi = self.int((s + 1).div_euclid(2));
        i += 1;
        let neg_one = self.int(-1);
        let mut a2 = self.div_(
            &self.rem_z(&a0, &a1, x)?,
            &self.sr_abs(&self.pow_(&neg_one, &deg_dif_p1)),
        );
        let mut sigma2 = self.sr_lc(&a2, Some(x))?;
        let mut d1 = self.int(d1);
        let mut d2 = self.sr_deg(&a2, x)?;
        let mut p1 = self.sub_(&d1, &d2);
        let p_int = |e: &Expr| -> i64 {
            e.as_number()
                .and_then(|n| n.as_integer())
                .and_then(|i| i.to_i64())
                .unwrap_or(0)
        };
        let mut sgn_den = self.compute_sign(&sigma1, p_int(&p0) + 1);
        let psi = self.add_(vec![self.int(i), phi.clone(), p_odd_index_sum.clone()]);
        let num = self.pow_(&neg_one, &psi);
        subres.push(if self.sign_positive(&num, &sgn_den)? {
            a2.clone()
        } else {
            self.neg_(&a2)
        });
        if self.is_odd_expr(&p1) {
            s += 1;
        }
        let p1m1 = self.sub_(&p1, &self.one());
        if self.sr_positive(&p1m1)? {
            sgn_den = self.mul_(vec![sgn_den, self.compute_sign(&sigma1, p_int(&p1m1))]);
        }
        while !self.is_lt(&d2, &self.one()).unwrap_or(true) {
            phi = self.int((s + 1).div_euclid(2));
            if i % 2 == 1 {
                p_odd_index_sum = self.add_(vec![p_odd_index_sum, p1.clone()]);
            }
            (a0, a1, d1) = (a1, a2, d2.clone());
            p0 = p1;
            i += 1;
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
            let sigma3 = self.sr_lc(&a2, Some(x))?;
            d2 = self.sr_deg(&a2, x)?;
            p1 = self.sub_(&d1, &d2);
            let psi = self.add_(vec![self.int(i), phi.clone(), p_odd_index_sum.clone()]);
            (sigma1, sigma2) = (sigma2, sigma3);
            sgn_den = self.mul_(vec![self.compute_sign(&sigma1, p_int(&p0) + 1), sgn_den]);
            let num = self.pow_(&neg_one, &psi);
            subres.push(if self.sign_positive(&num, &sgn_den)? {
                a2.clone()
            } else {
                self.neg_(&a2)
            });
            if self.is_odd_expr(&p1) {
                s += 1;
            }
            let p1m1 = self.sub_(&p1, &self.one());
            if self.sr_positive(&p1m1)? {
                sgn_den = self.mul_(vec![sgn_den, self.compute_sign(&sigma1, p_int(&p1m1))]);
            }
        }
        let _ = (p0, sigma2);
        pop_nan_or_zero(self, &mut subres);
        Ok(subres)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubresultantsQqZzAmvContextInternal {
    /// `summation(k, (k, 1, n))`.
    fn sum_to(&self, n: &Expr) -> Result<Expr>;
    /// `Abs(LC(q, x))**delta * p` when `p` and `q` are univariate in the
    /// same generator.
    fn z_scaled(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `num / den > 0` of signs.
    fn sign_positive(&self, num: &Expr, den: &Expr) -> Result<bool>;
    /// The denominator of `modified_subresultants_pg`'s sign: the signs of
    /// the leading coefficients to the sums of consecutive degree
    /// differences.
    fn pg_den(
        &self,
        rho_list: &[Expr],
        p_list: &[Expr],
        rho_minus_1: &Expr,
        deg_diff_new: &Expr,
    ) -> Expr;
    /// The subresultants from a modified subresultant sequence: each
    /// divided by `LC(f)**(deg f - deg g)` with the sign
    /// `(-1)**(j*(j-1)/2)` (`subresultants_pg`), or the inverse
    /// (`modified_subresultants_amv`, `scale`).
    fn rescale_sequence(&self, lst: Vec<Expr>, x: &Expr, scale: bool) -> Result<Vec<Expr>>;
    /// `degree(Poly(poly, x), x)` as SymPy gives it.
    fn sr_degree_x(&self, p: &Expr, x: &Expr) -> Result<Expr>;
    /// `e % 2 == 1` for an integer (or infinite) expression.
    fn is_odd_expr(&self, e: &Expr) -> bool;
}

impl SubresultantsQqZzAmvContextInternal for crate::Context {
    fn sum_to(&self, n: &Expr) -> Result<Expr> {
        let k = self.dummy(Some("k"), &[], None)?;
        self.summation1(&k, &k, &self.one(), n)
    }
    fn z_scaled(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let pp = self.sr_poly(p, &[], None)?;
        let qp = self.sr_poly(q, &[], None)?;
        if pp.gens.len() != 1 || qp.gens.len() != 1 || pp.gens != qp.gens {
            return Ok(None);
        }
        let delta = self.add_(vec![
            self.sub_(&self.sr_deg(p, x)?, &self.sr_deg(q, x)?),
            self.one(),
        ]);
        let lc = self.sr_abs(&self.sr_lc(q, Some(x))?);
        Ok(Some(self.mul_(vec![self.pow_(&lc, &delta), p.clone()])))
    }
    fn sign_positive(&self, num: &Expr, den: &Expr) -> Result<bool> {
        self.sr_positive(&self.sr_sign(&self.div_(num, den)))
    }
    fn pg_den(
        &self,
        rho_list: &[Expr],
        p_list: &[Expr],
        rho_minus_1: &Expr,
        deg_diff_new: &Expr,
    ) -> Expr {
        let n = rho_list.len();
        let mut den = self.one();
        let full = deg_diff_new.is_zero();
        let upto = if full { n } else { n - 1 };
        for k in 0..upto {
            let e = self.add_(vec![p_list[k].clone(), p_list[k + 1].clone()]);
            den = self.mul_(vec![den, self.pow_(&rho_list[k], &e)]);
        }
        den = self.mul_(vec![den, rho_minus_1.clone()]);
        if !full {
            let expo = self.sub_(
                &self.add_(vec![p_list[n - 1].clone(), p_list[n].clone()]),
                deg_diff_new,
            );
            den = self.mul_(vec![den, self.pow_(&rho_list[n - 1], &expo)]);
        }
        den
    }
    fn rescale_sequence(&self, lst: Vec<Expr>, x: &Expr, scale: bool) -> Result<Vec<Expr>> {
        if lst.is_empty() || lst.len() == 2 {
            return Ok(lst);
        }
        let d = self.sub_(&self.sr_deg(&lst[0], x)?, &self.sr_deg(&lst[1], x)?);
        let lcf = self.pow_(&self.sr_lc(&lst[0], None)?, &d);
        let mut out = vec![lst[0].clone(), lst[1].clone()];
        let degs = lst
            .iter()
            .map(|p| self.sr_degree_x(p, x))
            .collect::<Result<Vec<_>>>()?;
        let deg = degs[0].clone();
        let n = degs.len();
        for (k, s) in lst[2..].iter().enumerate().take(n.saturating_sub(2)) {
            let m = self.sub_(&degs[k + 1], &self.one());
            let j = self.sub_(&deg, &m);
            let half = self.div_(
                &self.mul_(vec![j.clone(), self.sub_(&j, &self.one())]),
                &self.int(2),
            );
            let fact = self.pow_(&self.int(-1), &half);
            let neg = self.sr_sign(&fact) == self.int(-1);
            let t = if neg { self.neg_(s) } else { s.clone() };
            out.push(if scale {
                self.sr_simplify(&self.mul_(vec![t, lcf.clone()]))?
            } else {
                self.div_(&t, &lcf)
            });
        }
        Ok(out)
    }
    fn sr_degree_x(&self, p: &Expr, x: &Expr) -> Result<Expr> {
        let poly = self.sr_poly(p, std::slice::from_ref(x), None)?;
        Ok(self.sr_deg_expr(self.poly_degree(&poly, 0)))
    }
    fn is_odd_expr(&self, e: &Expr) -> bool {
        match e.as_number().and_then(|n| n.as_integer()) {
            Some(i) => num_integer::Integer::is_odd(&i.to_big()),
            None => false,
        }
    }
}

#[cfg(test)]
mod input_lineage_tests {
    use super::*;
    use crate::expr::Context;

    #[test]
    fn equal_zero_inputs_retain_both_argument_positions() {
        let c = Context::new();
        let x = c.symbol("x");
        assert_eq!(
            c.subresultants_amv_items(&c.zero(), &c.zero(), &x).unwrap(),
            vec![SubresultantItem::FirstInput, SubresultantItem::SecondInput],
        );
    }

    #[test]
    fn degree_swap_retains_inputs_but_not_the_computed_constant() {
        let c = Context::new();
        let x = c.symbol("x");
        let f = c.add_(vec![x.clone(), c.one()]);
        let g = c.add_(vec![c.pow_(&x, &c.int(2)), c.one()]);
        assert_eq!(
            c.subresultants_amv_items(&f, &g, &x).unwrap(),
            vec![
                SubresultantItem::SecondInput,
                SubresultantItem::FirstInput,
                SubresultantItem::Computed(c.int(2)),
            ],
        );
    }
}

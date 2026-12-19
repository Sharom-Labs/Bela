//! Division of sparse polynomials: by several divisors (`PolyElement.div`,
//! `rem`), by a term (`quo_term`), and pseudo-division in one generator
//! (`prem`, `pdiv`, `subresultants`).

use super::SPoly;
use crate::domain::{Coef, PResult, PolyError};

impl SPoly {
    /// `f.div([f1, ..., fs])`: quotients and remainder, each leading term
    /// divided by the first divisor whose leading term divides it.
    pub fn div_many(&self, fv: &[SPoly]) -> PResult<(Vec<SPoly>, SPoly)> {
        self.div_many_impl::<true>(fv)
    }

    fn div_many_impl<const QUOTIENTS: bool>(&self, fv: &[SPoly]) -> PResult<(Vec<SPoly>, SPoly)> {
        if fv.iter().any(SPoly::is_zero) {
            return Err(PolyError::ZeroDivision);
        }
        let ring = &self.ring;
        if self.is_zero() {
            return Ok((vec![], SPoly::zero(ring)));
        }
        if fv.iter().any(|f| f.ring != self.ring) {
            return Err(PolyError::Value(
                "self and f must have the same ring".into(),
            ));
        }
        let k = self.k().clone();
        let mut qv = if QUOTIENTS {
            vec![SPoly::zero(ring); fv.len()]
        } else {
            vec![]
        };
        let mut p = self.clone();
        let mut r = SPoly::zero(ring);
        // The divisors remain immutable during reduction. Borrow their
        // leading terms instead of copying each monomial and coefficient.
        let lts: Vec<_> = fv
            .iter()
            .map(|g| g.leading_term().expect("nonzero divisor"))
            .collect();
        while let Some((pm, pc)) = p.leading_term() {
            let mut reduction = None;
            for (i, &(gm, gc)) in lts.iter().enumerate() {
                if let Some(term) = self.term_div((pm, pc), (gm, gc))? {
                    reduction = Some((i, term));
                    break;
                }
            }
            if let Some((i, (m, c))) = reduction {
                if QUOTIENTS {
                    qv[i].iadd_term(m.clone(), c.clone());
                }
                let negc = k.neg(&c);
                for (fk, fc) in &fv[i].terms {
                    p.iadd_term(super::mono_mul(fk, &m), k.mul(fc, &negc));
                }
            } else {
                let key = pm.clone();
                let (monom, coefficient) = p.terms.remove_entry(&key).expect("leading term");
                r.iadd_term(monom, coefficient);
            }
        }
        Ok((qv, r))
    }

    /// `f.rem([g1, ...])`.
    pub fn rem_many(&self, g: &[SPoly]) -> PResult<SPoly> {
        if g.iter().any(SPoly::is_zero) {
            return Err(PolyError::ZeroDivision);
        }
        if self.is_zero() {
            return Ok(self.clone());
        }
        // Remainder-only reductions (notably Groebner normal forms) need
        // no quotient maps or copies of their monomials and coefficients.
        Ok(self.div_many_impl::<false>(g)?.1)
    }

    /// `f.quo_term((m, c))`: each term divided by the term, those it
    /// doesn't divide dropped.
    pub fn quo_term(&self, m: &[usize], c: &Coef) -> PResult<SPoly> {
        if c.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        if self.is_zero() {
            return Ok(SPoly::zero(&self.ring));
        }
        if m.iter().all(|&e| e == 0) {
            return self.quo_ground(c);
        }
        let m = m.to_vec();
        let mut terms = vec![];
        for (fm, fc) in self.terms.in_order() {
            if let Some(t) = self.term_div((fm, fc), (&m, c))? {
                terms.push(t);
            }
        }
        Ok(self.new_like(terms))
    }

    /// `f.coeff_wrt(x_i, deg)`: the coefficient of `x_i**deg`, as a
    /// polynomial of the same ring.
    pub fn coeff_wrt(&self, i: usize, deg: usize) -> SPoly {
        self.new_like(
            self.terms
                .iter()
                .filter(|(m, _)| m[i] == deg)
                .map(|(m, c)| {
                    let mut m = m.clone();
                    m[i] = 0;
                    (m, c.clone())
                }),
        )
    }

    /// `f.prem(g, x_i)`: the pseudo-remainder in `x_i`.
    pub fn prem_in(&self, g: &SPoly, i: usize) -> PResult<SPoly> {
        let dg = g.degree_in(i).ok_or(PolyError::ZeroDivision)?;
        let Some(df) = self.degree_in(i).filter(|&d| d >= dg) else {
            return Ok(self.clone());
        };
        let mut n = df - dg + 1;
        let lc_g = g.coeff_wrt(i, dg);
        let mut r = self.clone();
        let mut dr = df;
        loop {
            let lc_r = r.coeff_wrt(i, dr);
            let j = dr - dg;
            n -= 1;
            let xp = SPoly::generator(&self.ring, i).pow(j);
            r = r.mul(&lc_g).sub(&g.mul(&lc_r).mul(&xp));
            match r.degree_in(i) {
                Some(d) if d >= dg => dr = d,
                _ => break,
            }
        }
        Ok(r.mul(&lc_g.pow(n)))
    }

    /// `f.pdiv(g, x_i)`: `(q, r)`. SymPy starts the quotient at the
    /// generator's index, and returns that integer when `f`'s degree is
    /// below `g`'s (`Err(index)` here).
    pub fn pdiv_in(&self, g: &SPoly, i: usize) -> PResult<Result<(SPoly, SPoly), (usize, SPoly)>> {
        let dg = g.degree_in(i).ok_or(PolyError::ZeroDivision)?;
        let Some(df) = self.degree_in(i).filter(|&d| d >= dg) else {
            return Ok(Err((i, self.clone())));
        };
        let ring = &self.ring;
        let mut n = df - dg + 1;
        let lc_g = g.coeff_wrt(i, dg);
        let mut q = SPoly::ground(ring, ring.dom.from_int(i as i64));
        let mut r = self.clone();
        let mut dr = df;
        loop {
            let lc_r = r.coeff_wrt(i, dr);
            let j = dr - dg;
            n -= 1;
            let xp = SPoly::generator(ring, i).pow(j);
            q = q.mul(&lc_g).add(&lc_r.mul(&xp));
            r = r.mul(&lc_g).sub(&g.mul(&lc_r).mul(&xp));
            match r.degree_in(i) {
                Some(d) if d >= dg => dr = d,
                _ => break,
            }
        }
        let c = lc_g.pow(n);
        Ok(Ok((q.mul(&c), r.mul(&c))))
    }

    /// `f.subresultants(g, x_i)`: the subresultant PRS. SymPy returns
    /// `[0, 0]` or `[f, 1]` for a zero argument (`Err` here, with `None`
    /// standing for `0`).
    #[allow(clippy::type_complexity)]
    pub fn subresultants_in(
        &self,
        g: &SPoly,
        i: usize,
    ) -> PResult<Result<Vec<SPoly>, Option<SPoly>>> {
        let deg = |p: &SPoly| p.degree_in(i).map_or(-1, |d| d as i64);
        let (mut f, mut g) = (self.clone(), g.clone());
        let (mut n, mut m) = (deg(&f), deg(&g));
        if n < m {
            std::mem::swap(&mut f, &mut g);
            std::mem::swap(&mut n, &mut m);
        }
        if f.is_zero() {
            return Ok(Err(None));
        }
        if g.is_zero() {
            return Ok(Err(Some(f)));
        }
        let ring = f.ring.clone();
        let k = ring.dom.clone();
        let mut out = vec![f.clone(), g.clone()];
        let mut d = (n - m) as usize;
        let b = if (d + 1) % 2 == 0 {
            k.one()
        } else {
            k.neg(&k.one())
        };
        let mut h = f.prem_in(&g, i)?.mul_ground(&b);
        let mut lc = g.coeff_wrt(i, m as usize);
        let mut c = lc.pow(d);
        c = c.neg();
        while !h.is_zero() {
            let kdeg = h.degree_in(i).unwrap();
            out.push(h.clone());
            let mm = m as usize;
            f = g;
            g = h;
            d = mm - kdeg;
            m = kdeg as i64;
            let b = lc.neg().mul(&c.pow(d));
            h = f.prem_in(&g, i)?.exquo(&b)?;
            lc = g.coeff_wrt(i, kdeg);
            if d > 1 {
                let p = lc.neg().pow(d);
                let q = c.pow(d - 1);
                c = p.exquo(&q)?;
            } else {
                c = lc.neg();
            }
        }
        Ok(Ok(out))
    }
}

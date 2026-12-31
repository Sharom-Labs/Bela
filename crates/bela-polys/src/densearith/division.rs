use super::*;

// -- division -------------------------------------------------------------------

pub(super) fn division_failed() -> PolyError {
    PolyError::PolynomialDivisionFailed
}

/// `dup_pdiv(f, g, K)`: pseudo-division.
pub fn dup_pdiv(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let (mut q, mut r, mut dr) = (vec![], f.to_vec(), df);
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    if df < dg {
        return Ok((q, r));
    }
    let mut big_n = df - dg + 1;
    let lc_g = dup_lc(g, k);
    loop {
        crate::domain::within_work()?;
        let lc_r = dup_lc(&r, k);
        let j = (dr - dg) as usize;
        big_n -= 1;
        let qq = dup_mul_ground(&q, &lc_g, k);
        q = dup_add_term(&qq, &lc_r, j, k);
        let rr = dup_mul_ground(&r, &lc_g, k);
        let gg = dup_mul_term(g, &lc_r, j, k);
        r = dup_sub(&rr, &gg, k);
        let prev = dr;
        dr = dup_degree(&r);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    let c = k.pow(&lc_g, big_n as usize);
    Ok((dup_mul_ground(&q, &c, k), dup_mul_ground(&r, &c, k)))
}

/// `dup_prem(f, g, K)`: pseudo-remainder.
pub fn dup_prem(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let (mut r, mut dr) = (f.to_vec(), df);
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    if df < dg {
        return Ok(r);
    }
    let mut big_n = df - dg + 1;
    let lc_g = dup_lc(g, k);
    let cancel_leading = prem_cancels_leading(k);
    loop {
        crate::domain::within_work()?;
        let lc_r = dup_lc(&r, k);
        let j = (dr - dg) as usize;
        big_n -= 1;
        let (rr, gg) = if cancel_leading {
            (
                dup_strip(dup_mul_ground(&r[1..], &lc_g, k)),
                dup_strip(dup_mul_term(&g[1..], &lc_r, j, k)),
            )
        } else {
            (dup_mul_ground(&r, &lc_g, k), dup_mul_term(g, &lc_r, j, k))
        };
        r = dup_sub(&rr, &gg, k);
        let prev = dr;
        dr = dup_degree(&r);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    Ok(dup_mul_ground(&r, &k.pow(&lc_g, big_n as usize), k))
}

/// `dup_pquo(f, g, K)`.
pub fn dup_pquo(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    Ok(dup_pdiv(f, g, k)?.0)
}

/// `dup_pexquo(f, g, K)`.
pub fn dup_pexquo(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let (q, r) = dup_pdiv(f, g, k)?;
    if r.is_empty() {
        Ok(q)
    } else {
        Err(PolyError::ExactQuotientFailed)
    }
}

/// `dmp_pdiv(f, g, u, K)`.
pub fn dmp_pdiv(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    if u == 0 {
        let (q, r) = dup_pdiv(f.leaf(), g.leaf(), k)?;
        return Ok((Dmp::L(q), Dmp::L(r)));
    }
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if dg < 0 {
        return Err(PolyError::ZeroDivision);
    }
    let (mut q, mut r, mut dr) = (dmp_zero(u), f.clone(), df);
    if df < dg {
        return Ok((q, r));
    }
    let mut big_n = df - dg + 1;
    let lc_g = dmp_lc(g, u);
    loop {
        crate::domain::within_work()?;
        let lc_r = dmp_lc(&r, u);
        let j = (dr - dg) as usize;
        big_n -= 1;
        let qq = dmp_mul_term(&q, &lc_g, 0, u, k);
        q = dmp_add_term(&qq, &lc_r, j, u, k);
        let rr = dmp_mul_term(&r, &lc_g, 0, u, k);
        let gg = dmp_mul_term(g, &lc_r, j, u, k);
        r = dmp_sub(&rr, &gg, u, k);
        let prev = dr;
        dr = dmp_degree(&r, u);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    let c = dmp_pow(&lc_g, big_n as usize, u - 1, k);
    Ok((dmp_mul_term(&q, &c, 0, u, k), dmp_mul_term(&r, &c, 0, u, k)))
}

/// Concrete exact commutative coefficient rings. EX/EXRAW and inexact
/// fields keep the full arithmetic, including their hooks/rounding.
pub(super) fn prem_cancels_leading(mut k: &Dom) -> bool {
    loop {
        match k {
            Dom::Poly(ring) | Dom::Frac(ring) => k = &ring.dom,
            _ => {
                return matches!(
                    k,
                    Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I | Dom::FF(_) | Dom::Alg(_)
                );
            }
        }
    }
}

/// Multiply only the tail: the leading products in a pseudo-remainder
/// elimination cancel by commutativity. Strip before subtracting so skipped
/// zero coefficients and constant divisors retain canonical degree alignment.
fn prem_tail(f: &Dmp, c: &Dmp, shift: usize, u: usize, k: &Dom) -> Dmp {
    let mut terms: Vec<Dmp> = f.node()[1..]
        .iter()
        .map(|a| dmp_mul(a, c, u - 1, k))
        .collect();
    terms.extend(dmp_zeros(shift, u - 1));
    dmp_strip(Dmp::N(terms), u)
}

/// `dmp_prem(f, g, u, K)`.
pub fn dmp_prem(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_prem(f.leaf(), g.leaf(), k)?));
    }
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if dg < 0 {
        return Err(PolyError::ZeroDivision);
    }
    let (mut r, mut dr) = (f.clone(), df);
    if df < dg {
        return Ok(r);
    }
    let mut big_n = df - dg + 1;
    let lc_g = dmp_lc(g, u);
    let cancel_leading = prem_cancels_leading(k);
    loop {
        crate::domain::within_work()?;
        let lc_r = dmp_lc(&r, u);
        let j = (dr - dg) as usize;
        big_n -= 1;
        let (rr, gg) = if cancel_leading {
            (prem_tail(&r, &lc_g, 0, u, k), prem_tail(g, &lc_r, j, u, k))
        } else {
            (
                dmp_mul_term(&r, &lc_g, 0, u, k),
                dmp_mul_term(g, &lc_r, j, u, k),
            )
        };
        r = dmp_sub(&rr, &gg, u, k);
        let prev = dr;
        dr = dmp_degree(&r, u);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    let c = dmp_pow(&lc_g, big_n as usize, u - 1, k);
    Ok(dmp_mul_term(&r, &c, 0, u, k))
}

/// `dmp_pquo(f, g, u, K)`.
pub fn dmp_pquo(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    Ok(dmp_pdiv(f, g, u, k)?.0)
}

/// `dmp_pexquo(f, g, u, K)`.
pub fn dmp_pexquo(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let (q, r) = dmp_pdiv(f, g, u, k)?;
    if dmp_zero_p(&r, u) {
        Ok(q)
    } else {
        Err(PolyError::ExactQuotientFailed)
    }
}

/// `dup_rr_div(f, g, K)`: division with remainder over a ring.
pub fn dup_rr_div(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    if df < dg {
        return Ok((vec![], f.to_vec()));
    }
    let lc_g = dup_lc(g, k);
    dup_long_div(
        f,
        g,
        k,
        |lc_r| {
            if !k.rem(lc_r, &lc_g)?.is_zero() {
                return Ok(None);
            }
            k.exquo(lc_r, &lc_g).map(Some)
        },
        |cf, c| Ok(k.mul(cf, c)),
    )
}

/// The long division loop of `dup_rr_div` and (exact domains) `dup_ff_div`,
/// updating the remainder in place: each step touches only the `deg g + 1`
/// coefficients `c*x**j*g` overlaps, rather than rebuilding the remainder
/// and quotient (`dup_sub`, `dup_add_term`), which made dividing a degree
/// `n` polynomial by a small one cost `O(n**2)`. The coefficients are the
/// same: the untouched positions are those SymPy subtracts zero from.
/// `step` gives the next quotient coefficient from the remainder's leading
/// one (`None` ends the division); `mul` multiplies a coefficient of `g`
/// by it.
fn dup_long_div(
    f: &[Coef],
    g: &[Coef],
    k: &Dom,
    mut step: impl FnMut(&Coef) -> PResult<Option<Coef>>,
    mul: impl Fn(&Coef, &Coef) -> PResult<Coef>,
) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let mut r = f.to_vec();
    let mut q: Vec<Coef> = vec![];
    // `r[start..]` is the remainder: `r[start]` is its nonzero leading
    // coefficient while `start < r.len()`.
    let mut start = 0usize;
    let mut dr = df;
    loop {
        crate::domain::within_work()?;
        let Some(c) = step(&r[start])? else { break };
        let j = (dr - dg) as usize;
        if c.is_zero() {
            // `dup_add_term` leaves `q`; `dup_mul_term` is empty, so the
            // degree does not drop.
            return Err(division_failed());
        }
        if q.is_empty() {
            q = vec![k.zero(); j + 1];
        }
        let qn = q.len();
        q[qn - j - 1] = c.clone();
        for (i, cf) in g.iter().enumerate() {
            let h = mul(cf, &c)?;
            r[start + i] = k.sub(&r[start + i], &h);
        }
        let prev = dr;
        while start < r.len() && r[start].is_zero() {
            start += 1;
        }
        dr = r.len() as i64 - start as i64 - 1;
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    r.drain(..start);
    Ok((q, r))
}

/// `dmp_rr_div(f, g, u, K)`.
pub fn dmp_rr_div(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    if u == 0 {
        let (q, r) = dup_rr_div(f.leaf(), g.leaf(), k)?;
        return Ok((Dmp::L(q), Dmp::L(r)));
    }
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if dg < 0 {
        return Err(PolyError::ZeroDivision);
    }
    let (mut q, mut r, mut dr) = (dmp_zero(u), f.clone(), df);
    if df < dg {
        return Ok((q, r));
    }
    let (lc_g, v) = (dmp_lc(g, u), u - 1);
    loop {
        crate::domain::within_work()?;
        let lc_r = dmp_lc(&r, u);
        let (c, rr) = dmp_rr_div(&lc_r, &lc_g, v, k)?;
        if !dmp_zero_p(&rr, v) {
            break;
        }
        let j = (dr - dg) as usize;
        q = dmp_add_term(&q, &c, j, u, k);
        let h = dmp_mul_term(g, &c, j, u, k);
        r = dmp_sub(&r, &h, u, k);
        let prev = dr;
        dr = dmp_degree(&r, u);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    Ok((q, r))
}

/// `dup_ff_div(f, g, K)`: division with remainder over a field.
pub fn dup_ff_div(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let (mut q, mut r, mut dr) = (vec![], f.to_vec(), df);
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    if df < dg {
        return Ok((q, r));
    }
    let lc_g = dup_lc(g, k);
    if k.is_exact() {
        return dup_long_div(
            f,
            g,
            k,
            |lc_r| k.exquo(lc_r, &lc_g).map(Some),
            |cf, c| k.try_mul(cf, c),
        );
    }
    loop {
        crate::domain::within_work()?;
        let lc_r = dup_lc(&r, k);
        let c = k.exquo(&lc_r, &lc_g)?;
        let j = (dr - dg) as usize;
        q = dup_add_term(&q, &c, j, k);
        // `dup_mul_term`, raising what cancelling a rational-function
        // product raises (an exact rational of an extreme Float).
        let mut h = vec![];
        if !c.is_zero() {
            h = g
                .iter()
                .map(|cf| k.try_mul(cf, &c))
                .collect::<PResult<Vec<Coef>>>()?;
            h.extend(std::iter::repeat_n(k.zero(), j));
        }
        r = dup_sub(&r, &h, k);
        let prev = dr;
        dr = dup_degree(&r);
        if dr < dg {
            break;
        } else if dr == prev && !k.is_exact() {
            // Remove the leading term a rounding error left.
            r = dup_strip(r[1..].to_vec());
            dr = dup_degree(&r);
            if dr < dg {
                break;
            }
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    Ok((q, r))
}

/// `dmp_ff_div(f, g, u, K)`.
pub fn dmp_ff_div(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    if u == 0 {
        let (q, r) = dup_ff_div(f.leaf(), g.leaf(), k)?;
        return Ok((Dmp::L(q), Dmp::L(r)));
    }
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if dg < 0 {
        return Err(PolyError::ZeroDivision);
    }
    let (mut q, mut r, mut dr) = (dmp_zero(u), f.clone(), df);
    if df < dg {
        return Ok((q, r));
    }
    let (lc_g, v) = (dmp_lc(g, u), u - 1);
    loop {
        crate::domain::within_work()?;
        let lc_r = dmp_lc(&r, u);
        let (c, rr) = dmp_ff_div(&lc_r, &lc_g, v, k)?;
        if !dmp_zero_p(&rr, v) {
            break;
        }
        let j = (dr - dg) as usize;
        q = dmp_add_term(&q, &c, j, u, k);
        let h = dmp_mul_term(g, &c, j, u, k);
        r = dmp_sub(&r, &h, u, k);
        let prev = dr;
        dr = dmp_degree(&r, u);
        if dr < dg {
            break;
        } else if dr >= prev {
            return Err(division_failed());
        }
    }
    Ok((q, r))
}

/// `dup_div(f, g, K)`.
pub fn dup_div(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Vec<Coef>, Vec<Coef>)> {
    if k.is_field() {
        dup_ff_div(f, g, k)
    } else {
        dup_rr_div(f, g, k)
    }
}

pub fn dup_rem(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    Ok(dup_div(f, g, k)?.1)
}

pub fn dup_quo(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    Ok(dup_div(f, g, k)?.0)
}

pub fn dup_exquo(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let (q, r) = dup_div(f, g, k)?;
    if r.is_empty() {
        Ok(q)
    } else {
        Err(PolyError::ExactQuotientFailed)
    }
}

/// `dmp_div(f, g, u, K)`.
pub fn dmp_div(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, Dmp)> {
    if k.is_field() {
        dmp_ff_div(f, g, u, k)
    } else {
        dmp_rr_div(f, g, u, k)
    }
}

pub fn dmp_rem(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    Ok(dmp_div(f, g, u, k)?.1)
}

pub fn dmp_quo(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    Ok(dmp_div(f, g, u, k)?.0)
}

pub fn dmp_exquo(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let (q, r) = dmp_div(f, g, u, k)?;
    if dmp_zero_p(&r, u) {
        Ok(q)
    } else {
        Err(PolyError::ExactQuotientFailed)
    }
}

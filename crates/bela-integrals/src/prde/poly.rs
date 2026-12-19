//! The polynomial parametric RDE: `prde_spde`, the no-cancellation cases,
//! the Liouvillian cancellation case and `param_poly_rischDE`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;
use bela_polytools::polymatrix::PolyMatrix;

use super::constraints::{constant_system, poly_linear_constraints};
use super::param::param_risch_de;
use super::{matrix_fn, row_of_polys};
use crate::risch::basics::{derivation, frac_in, gcdex_diophantine};
use crate::risch::poly as P;
use crate::risch::split::Frac;
use crate::risch::{Case, DiffExt, RResult, not_impl};

/// `prde_spde(a, b, Q, n, DE)`: `(A, B, Qq, R, n1)`.
#[allow(clippy::type_complexity)]
pub fn prde_spde(
    c: &Context,
    a: &Poly,
    b: &Poly,
    q: &[Poly],
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Poly, Poly, Vec<Poly>, Vec<Poly>, Expr)> {
    let t = de.t.clone();
    let mut rs = vec![];
    let mut zs = vec![];
    for qi in q {
        let (r, z) = gcdex_diophantine(c, b, a, qi)?;
        rs.push(r);
        zs.push(z);
    }
    let bb = P::add(c, b, &derivation(c, a, de, false)?)?;
    let mut qq = vec![];
    for (r, z) in rs.iter().zip(&zs) {
        qq.push(P::sub(c, z, &derivation(c, r, de, false)?)?);
    }
    let n1 = c.add_(vec![n.clone(), c.int(-P::deg_in(a, &t)?)]);
    Ok((a.clone(), bb, qq, rs, n1))
}

/// The matrix of the constants of `prde_no_cancel_b_*`: the constant
/// system of the coefficients of the `Q[i]`, then `[I, -I]`.
fn coefficient_system(c: &Context, q: &[Poly], m: usize, de: &mut DiffExt) -> RResult<PolyMatrix> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let dc = if q.iter().all(|qi| P::is_zero(c, qi)) {
        -1
    } else {
        let mut d = P::NEG_INF;
        for qi in q {
            d = d.max(P::deg_in(qi, &t)?);
        }
        d
    };
    let rows = (dc + 1) as usize;
    let mm = matrix_fn(c, rows, m, |i, j| P::nth1(c, &q[j], i as i64), ts)?;
    let (a, _) = constant_system(c, &mm, &c.pm_zeros(rows, 1, ts), de)?;
    let eye = c.pm_eye(m, ts);
    let top = c.pm_row_join(&a, &c.pm_zeros(a.rows, m, ts))?;
    let bottom = c.pm_row_join(&eye, &c.pm_neg(&eye))?;
    Ok(c.pm_col_join(&top, &bottom)?)
}

/// The integer value of a degree bound.
fn bound_i64(n: &Expr) -> RResult<i64> {
    crate::rde::special::as_i64(n).ok_or_else(|| {
        crate::error::Error::Type("'Rational' object cannot be interpreted as an integer".into())
            .into()
    })
}

/// `prde_no_cancel_b_large(b, Q, n, DE)`: `(H, A)`.
pub fn prde_no_cancel_b_large(
    c: &Context,
    b: &Poly,
    q: Vec<Poly>,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Vec<Poly>, PolyMatrix)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let db = P::deg_in(b, &t)?;
    let m = q.len();
    let mut q = q;
    let mut h = vec![P::poly_int(c, 0, &t)?; m];
    let n = bound_i64(n)?;
    for nn in (0..=n).rev() {
        for i in 0..m {
            let si = c.div_(&P::nth1(c, &q[i], nn + db), &P::lc(c, b));
            let sitn = P::poly(c, &c.mul_(vec![si, c.pow_(&t, &c.int(nn))]), ts)?;
            h[i] = P::add(c, &h[i], &sitn)?;
            let d = derivation(c, &sitn, de, false)?;
            q[i] = P::sub(c, &P::sub(c, &q[i], &d)?, &P::mul(c, b, &sitn)?)?;
        }
    }
    let a = coefficient_system(c, &q, m, de)?;
    Ok((h, a))
}

/// `prde_no_cancel_b_small(b, Q, n, DE)`: `(H, A)`.
pub fn prde_no_cancel_b_small(
    c: &Context,
    b: &Poly,
    q: Vec<Poly>,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Vec<Poly>, PolyMatrix)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let m = q.len();
    let mut q = q;
    let mut h = vec![P::poly_int(c, 0, &t)?; m];
    let n = bound_i64(n)?;
    let dd = P::deg_in(&de.d, &t)?;
    for nn in (1..=n).rev() {
        for i in 0..m {
            let si = c.div_(
                &P::nth1(c, &q[i], nn + dd - 1),
                &c.mul_(vec![c.int(nn), P::lc(c, &de.d)]),
            );
            let sitn = P::poly(c, &c.mul_(vec![si, c.pow_(&t, &c.int(nn))]), ts)?;
            h[i] = P::add(c, &h[i], &sitn)?;
            let d = derivation(c, &sitn, de, false)?;
            q[i] = P::sub(c, &P::sub(c, &q[i], &d)?, &P::mul(c, b, &sitn)?)?;
        }
    }
    let db = P::deg_in(b, &t)?;
    if db > 0 {
        for i in 0..m {
            let si = P::poly(c, &c.div_(&P::nth1(c, &q[i], db), &P::lc(c, b)), ts)?;
            h[i] = P::add(c, &h[i], &si)?;
            let d = derivation(c, &si, de, false)?;
            q[i] = P::sub(c, &P::sub(c, &q[i], &d)?, &P::mul(c, b, &si)?)?;
        }
        let a = coefficient_system(c, &q, m, de)?;
        return Ok((h, a));
    }
    let (f, bm) = if de.case != Case::Base {
        let (f, bm) = de.with_decrement(|de| -> RResult<(Vec<Frac>, PolyMatrix)> {
            let t0 = de.t.clone();
            let (ba, bd) = frac_in(c, &P::ex(c, b), &t0, false, true)?;
            let mut q0 = vec![];
            for qi in &q {
                q0.push(frac_in(c, &P::tc(c, qi), &t0, false, true)?);
            }
            param_risch_de(c, &ba, &bd, &q0, de)
        })?;
        let f = f
            .iter()
            .map(|(fa, fd)| P::poly_field(c, &c.div_(&P::ex(c, fa), &P::ex(c, fd)), ts))
            .collect::<crate::error::Result<Vec<_>>>()?;
        let bm = c.pm_from_exprs(bm.rows, bm.cols, &c.pm_exprs(&bm), ts)?;
        (f, bm)
    } else {
        let f = vec![P::poly_field(c, &c.one(), ts)?];
        let mut items: Vec<Expr> = q.iter().map(|qi| P::tc(c, qi)).collect();
        items.push(c.zero());
        let bm = c.pm_from_exprs(1, items.len(), &items, ts)?;
        (f, bm)
    };
    let mut d = P::NEG_INF;
    for qi in &q {
        d = d.max(P::deg_in(qi, &t)?);
    }
    let a = if d > 0 {
        let mm = matrix_fn(c, d as usize, m, |i, j| P::nth1(c, &q[j], i as i64 + 1), ts)?;
        constant_system(c, &mm, &c.pm_zeros(d as usize, 1, ts), de)?.0
    } else {
        c.pm_from_exprs(0, m, &[], ts)?
    };
    let r = f.len();
    let eye = c.pm_eye(m, ts);
    let a = c.pm_row_join(&a, &c.pm_zeros(a.rows, r + m, ts))?;
    let bm = c.pm_row_join(&bm, &c.pm_zeros(bm.rows, m, ts))?;
    let cm = c.pm_row_join(
        &c.pm_row_join(&eye, &c.pm_zeros(m, r, ts))?,
        &c.pm_neg(&eye),
    )?;
    let mut fh = f;
    fh.extend(h);
    Ok((fh, c.pm_col_join(&c.pm_col_join(&a, &bm)?, &cm)?))
}

/// `prde_cancel_liouvillian(b, Q, n, DE)`: `(H, M)`.
pub fn prde_cancel_liouvillian(
    c: &Context,
    b: &Poly,
    q: Vec<Poly>,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Vec<Poly>, PolyMatrix)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let mut hh: Vec<Poly> = vec![];
    let mut q = q;
    let mut bab: Option<(Poly, Poly)> = None;
    if de.case == Case::Primitive {
        bab = Some(de.with_decrement(|de| -> RResult<(Poly, Poly)> {
            let lt = de.t.clone();
            Ok(frac_in(c, &P::ex(c, b), &lt, false, true)?)
        })?);
    }
    let n = bound_i64(n)?;
    // bela correction (SymPy 1.14 bug): the coefficient of t**i in
    // D(y*t**i) + b*y*t**i is Dy + (b + i*Dt/t)*y with t THIS level's
    // monomial. SymPy computes Dt/t inside DecrementLevel, so it takes the
    // logarithmic derivative of the monomial below (1 for exp(x), 1/x for
    // x). The coefficient problems were then the wrong equations: their
    // "solutions" did not solve the caller's equation, and limited
    // integration returned wrong answers, after which the Risch algorithm
    // claimed a false NonElementaryIntegral (FriCAS integ.input 159, 169).
    let eta = if de.case == Case::Exp {
        let dt = P::ex(c, &derivation(c, &P::poly1(c, &t, &t)?, de, false)?);
        Some(c.cancel(&c.div_(&dt, &t), &[])?)
    } else {
        None
    };
    let mut mm: Option<PolyMatrix> = None;
    for i in (0..=n).rev() {
        if let Some(eta) = &eta {
            bab = Some(de.with_decrement(|de| -> RResult<(Poly, Poly)> {
                let lt = de.t.clone();
                let w = c.mul_(vec![c.int(i), eta.clone()]);
                let wp = P::poly(c, &w, &b.gens)?;
                let s = P::add(c, b, &wp)?;
                Ok(frac_in(c, &P::ex(c, &s), &lt, false, true)?)
            })?);
        }
        let (ba, bd) = bab.clone().ok_or_else(|| {
            crate::error::Error::NotImplemented(format!(
                "prde_cancel_liouvillian in the {} case",
                de.case.name()
            ))
        })?;
        let (fi, ai) = de.with_decrement(|de| -> RResult<(Vec<Frac>, PolyMatrix)> {
            let lt = de.t.clone();
            let mut qy = vec![];
            for qq in &q {
                qy.push(frac_in(c, &P::nth1(c, qq, i), &lt, false, true)?);
            }
            param_risch_de(c, &ba, &bd, &qy, de)
        })?;
        let fi = fi
            .iter()
            .map(|(fa, fd)| P::poly_field(c, &c.div_(&P::ex(c, fa), &P::ex(c, fd)), ts))
            .collect::<crate::error::Result<Vec<_>>>()?;
        let ai = c.pm_from_exprs(ai.rows, ai.cols, &c.pm_exprs(&ai), ts)?;
        let ri = fi.len();
        mm = Some(match mm {
            None => ai,
            Some(m0) => {
                let right = c.pm_row_join(&m0, &c.pm_zeros(m0.rows, ri, ts))?;
                c.pm_col_join(&ai, &right)?
            }
        });
        let mut hi = vec![];
        let mut fs = vec![];
        for f in &fi {
            let ti = P::poly(c, &c.pow_(&t, &c.int(i)), &f.gens)?;
            let hji = P::mul(c, f, &ti)?;
            let d = derivation(c, &hji, de, false)?;
            fs.push(P::neg(c, &P::sub(c, &d, &P::mul(c, b, &hji)?)?));
            hi.push(hji);
        }
        hh.extend(hi);
        q.extend(fs);
    }
    let mm = mm.ok_or_else(|| {
        crate::error::Error::Type("local variable 'M' referenced before assignment".into())
    })?;
    Ok((hh, mm))
}

/// `param_poly_rischDE(a, b, q, n, DE)`: `(h, A)`.
pub fn param_poly_risch_de(
    c: &Context,
    a: &Poly,
    b: &Poly,
    q: &[Poly],
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Vec<Poly>, PolyMatrix)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let m = q.len();
    if c.is_lt(n, &c.zero()) == Some(true) {
        if q.iter().all(|qi| P::is_zero(c, qi)) {
            return Ok((vec![], c.pm_zeros(1, m, ts)));
        }
        let mut nn = P::NEG_INF;
        for qi in q {
            nn = nn.max(P::deg_in(qi, &t)?);
        }
        let mm = matrix_fn(
            c,
            (nn + 1) as usize,
            m,
            |i, j| P::nth1(c, &q[j], i as i64),
            ts,
        )?;
        let z = c.pm_zeros(mm.rows, 1, ts);
        let (a, _) = constant_system(c, &mm, &z, de)?;
        return Ok((vec![], a));
    }
    if P::is_ground(a) {
        let la = P::lc(c, a);
        let b = P::ground(c, &P::to_field(c, b)?, "exquo", &la)?;
        let q = q
            .iter()
            .map(|qi| P::ground(c, &P::to_field(c, qi)?, "exquo", &la))
            .collect::<crate::error::Result<Vec<_>>>()?;
        let bz = P::is_zero(c, &b);
        let dd = P::deg(&de.d);
        let base = de.case == Case::Base;
        if !bz && (base || P::deg(&b) > 0.max(dd - 1)) {
            return prde_no_cancel_b_large(c, &b, q, n, de);
        }
        if (bz || P::deg(&b) < dd - 1) && (base || dd >= 2) {
            return prde_no_cancel_b_small(c, &b, q, n, de);
        }
        if dd >= 2 && P::deg(&b) == dd - 1 {
            let lb = P::lc(c, &P::repoly(c, &b, &[])?);
            let ld = P::lc(c, &P::repoly(c, &de.d, &[])?);
            if crate::rde::lt(c, &c.neg_(&c.div_(&lb, &ld)), n)? {
                return Err(not_impl("prde_no_cancel_b_equal() is not yet implemented."));
            }
        }
        if matches!(de.case, Case::Primitive | Case::Exp) {
            return prde_cancel_liouvillian(c, &b, q, n, de);
        }
        return Err(not_impl(
            "non-linear and hypertangent cases have not yet been implemented",
        ));
    }
    let mut alpha = c.poly_per(
        a,
        bela_polys::densebasic::dmp_one(a.gens.len() - 1, &a.dom),
    );
    let zero = c.poly_per(a, bela_polys::densebasic::dmp_zero(a.gens.len() - 1));
    let mut beta = vec![zero; m];
    let (mut a, mut b, mut q, mut n) = (a.clone(), b.clone(), q.to_vec(), n.clone());
    let mut d = None;
    while c.is_le(&c.zero(), &n) == Some(true) {
        let (a2, b2, q2, r, n2) = prde_spde(c, &a, &b, &q, &n, de)?;
        (a, b, q, n) = (a2, b2, q2, n2);
        beta = beta
            .iter()
            .zip(&r)
            .map(|(bi, ri)| P::add(c, bi, &P::mul(c, &alpha, ri)?))
            .collect::<crate::error::Result<Vec<_>>>()?;
        alpha = P::mul(c, &alpha, &a)?;
        let g = P::gcd(c, &a, &b)?;
        let stop = !P::is_ground(&g);
        d = Some(g);
        if stop {
            break;
        }
    }
    let d = d.ok_or_else(|| {
        crate::error::Error::Type("local variable 'd' referenced before assignment".into())
    })?;
    let (qq, mm) = poly_linear_constraints(c, &q, &d)?;
    let (am, _) = constant_system(c, &mm, &c.pm_zeros(mm.rows, 1, ts), de)?;
    let v = c.pm_nullspace(&am)?;
    if v.is_empty() {
        return Ok((vec![], c.pm_eye(m, ts)));
    }
    let mqq = row_of_polys(c, &qq, ts)?;
    let mut r = vec![];
    for vj in &v {
        r.push(c.pm_mul(&mqq, vj)?.data[0].clone());
    }
    let mbeta = row_of_polys(c, &beta, ts)?;
    let mut f = vec![];
    for vj in &v {
        f.push(c.pm_mul(&mbeta, vj)?.data[0].clone());
    }
    let (g, bm) = param_poly_risch_de(c, &P::quo(c, &a, &d)?, &P::quo(c, &b, &d)?, &r, &n, de)?;
    let mut h = f;
    for gk in &g {
        h.push(P::mul(c, &alpha, gk)?);
    }
    let mut am = super::row_join_all(c, c.pm_neg(&c.pm_eye(m, ts)), &v)?;
    am = c.pm_row_join(&am, &c.pm_zeros(m, g.len(), ts))?;
    let low = c.pm_row_join(&c.pm_zeros(bm.rows, m, ts), &bm)?;
    am = c.pm_col_join(&am, &low)?;
    Ok((h, am))
}

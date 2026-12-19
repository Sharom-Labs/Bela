//! `laurent_series` and the recognition of derivatives and logarithmic
//! derivatives of rational functions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::basics::{PolyOrExpr, derivation, derivation_basic, frac_in, gcdex_diophantine};
use super::extension::{DiffExt, Given};
use super::poly as P;
use super::split::splitfactor_sqf;

/// The Dummies `z0, z1, ...` of `heurisch._symbols('z', n)`, made once
/// per context.
static Z_SYMBOLS: Mutex<Vec<(usize, Vec<Expr>)>> = Mutex::new(Vec::new());

fn z_symbols(c: &Context, n: usize) -> Result<Vec<Expr>> {
    let key = c as *const Context as usize;
    let mut cache = Z_SYMBOLS.lock().unwrap();
    let pos = match cache.iter().position(|(k, _)| *k == key) {
        Some(p) => p,
        None => {
            cache.push((key, vec![]));
            cache.len() - 1
        }
    };
    let list = &mut cache[pos].1;
    while list.len() < n {
        let name = format!("z{}", list.len());
        list.push(c.dummy(Some(&name), &[], None)?);
    }
    Ok(list[..n].to_vec())
}

/// `F.div(gcd(F, Q))[0]` for an expression `Q`: the generators of `gcd`
/// come from both (and the result is a poly, as an argument is one).
fn div_by_gcd(c: &Context, f: &Poly, g: &Expr) -> Result<Poly> {
    let ps = c
        .parallel_polys(&[P::ex(c, f), c.expand_(g)], &[])?
        .ok_or_else(|| Error::Polynomial("gcd: generators needed".into()))?;
    let gp = P::gcd(c, &ps[0], &ps[1])?;
    Ok(P::div(c, f, &gp)?.0)
}

/// `laurent_series(a, d, F, n, DE)`: `(delta_a, delta_d, H)`, the
/// principal parts of the Laurent series of `a/d` at the zeros of `F`.
pub fn laurent_series(
    c: &Context,
    a: &Poly,
    d: &Poly,
    f: &Poly,
    n: usize,
    de: &mut DiffExt,
) -> Result<Option<(Poly, Poly, Vec<Poly>)>> {
    if P::deg(f) == 0 {
        return Ok(Some((
            P::poly_int(c, 0, &de.t)?,
            P::poly_int(c, 1, &de.t)?,
            vec![],
        )));
    }
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let mut zz = z_symbols(c, n)?;
    let z = c.symbol("z");
    zz.insert(0, z.clone());
    let mut delta_a = P::poly_int(c, 0, &t)?;
    let mut delta_d = P::poly_int(c, 1, &t)?;
    let e = P::quo(c, d, &P::pow(c, f, n))?;
    let mut ha = a.clone();
    let mut hd = P::mul(c, &e, &P::poly(c, &c.pow_(&z, &c.int(n as i64)), ts)?)?;
    let df = derivation(c, f, de, false)?;
    let one = P::poly_int(c, 1, &t)?;
    let (b, _) = gcdex_diophantine(c, &e, f, &one)?;
    let (cc, _) = gcdex_diophantine(c, &df, f, &one)?;
    let mut f_store = f.clone();
    let mut v = vec![];
    let mut d_list = vec![];
    for j in 0..n {
        f_store = derivation(c, &f_store, de, false)?;
        v.push(c.div_(&P::ex(c, &f_store), &c.int(j as i64 + 1)));
        d_list.push(P::poly(c, &zz[j + 1], std::slice::from_ref(&zz[j]))?);
    }
    let mut de_new = DiffExt::from_given(
        c,
        Given {
            d_list,
            ..Default::default()
        },
    )?;
    let mut h_list = vec![];
    for j in 0..n {
        let zp = P::poly(c, &c.pow_(&z, &c.int((n + j) as i64)), ts)?;
        let zeha = P::mul(c, &P::mul(c, &zp, &P::pow(c, &e, j + 1))?, &ha)?;
        let (pa, pd) = P::cancel(c, &zeha, &hd)?;
        let qp = P::quo(c, &pa, &pd)?;
        let mut q = P::ex(c, &qp);
        for i in 0..=j {
            q = c.subs(&q, &zz[i], &v[i])?;
        }
        let dh = |p: &Poly, de: &mut DiffExt| -> Result<Poly> {
            let e = derivation_basic(c, &PolyOrExpr::Poly(p.clone()), de, false)?;
            P::poly(c, &e, ts)
        };
        let t1 = P::mul(c, &hd, &dh(&ha, de)?)?;
        let t2 = P::mul(c, &ha, &dh(&hd, de)?)?;
        let t3 = P::mul(c, &hd, &dh(&ha, &mut de_new)?)?;
        let t4 = P::mul(c, &ha, &dh(&hd, &mut de_new)?)?;
        let dha = P::sub(c, &P::add(c, &P::sub(c, &t1, &t2)?, &t3)?, &t4)?;
        let dhd = P::mul(c, &P::poly_int(c, j as i64 + 1, &t)?, &P::pow(c, &hd, 2))?;
        ha = dha;
        hd = dhd;
        let qbc = P::mul(
            c,
            &P::mul(c, &P::poly(c, &q, ts)?, &P::pow(c, &b, 1 + j))?,
            &P::pow(c, &cc, n + j),
        )?;
        h_list.push(qbc.clone());
        let ff = div_by_gcd(c, f, &q)?;
        let (fsa, fsd) = frac_in(c, &P::ex(c, &ff), &t, false, false)?;
        if P::deg_in(&fsa, &t)? - P::deg_in(&fsd, &t)? > 0 {
            let h = P::rem(c, &P::mul(c, &qbc, &fsd)?, &fsa)?;
            let alphas = P::real_roots(c, &fsa)?;
            for alpha in alphas {
                let lin = c.pow_(
                    &c.add_(vec![t.clone(), c.neg_(&alpha)]),
                    &c.int((n - j) as i64),
                );
                let lp = P::poly(c, &lin, ts)?;
                delta_a = P::add(
                    c,
                    &P::mul(c, &delta_a, &lp)?,
                    &P::mul(c, &P::poly(c, &P::eval(c, &h, &alpha)?, ts)?, &delta_d)?,
                )?;
                delta_d = P::mul(c, &delta_d, &lp)?;
            }
        }
    }
    let (delta_a, delta_d) = P::cancel(c, &delta_a, &delta_d)?;
    Ok(Some((delta_a, delta_d, h_list)))
}

/// `recognize_derivative(a, d, DE, z)`.
pub fn recognize_derivative(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
) -> Result<bool> {
    let (a, d) = P::cancel(c, a, d)?;
    let (_, r) = P::div(c, &a, &d)?;
    let (np, sp) = splitfactor_sqf(c, &d, de, true, z, false)?;
    let normal: Vec<_> = np.into_iter().filter(|(s, _)| P::deg(s) > 0).collect();
    if normal.iter().any(|(_, n)| *n == 1) {
        return Ok(false);
    }
    for (s, n) in sp {
        let Some((_, _, h)) = laurent_series(c, &r, &d, &s, n, de)? else {
            unreachable!("Laurent series always returns its triple");
        };
        let Some(last) = h.last() else {
            return Err(Error::Index("list index out of range".into()));
        };
        if !P::is_zero(
            c,
            &P::rem(c, last, &P::repoly(c, &s, std::slice::from_ref(&de.t))?)?,
        ) {
            return Ok(false);
        }
    }
    if !normal.is_empty() {
        return Err(Error::NotImplemented("recognize_derivative() cannot decide residue vanishing at nonconstant poles of order greater than 1.".into()));
    }
    Ok(true)
}

/// `recognize_log_derivative(a, d, DE, z)`.
pub fn recognize_log_derivative(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
) -> Result<bool> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let t = de.t.clone();
    let (a, d) = P::cancel(c, a, d)?;
    let (_, a) = P::div(c, &a, &d)?;
    let pz = P::poly1(c, &z, &t)?;
    let dd = derivation(c, &d, de, false)?;
    let q = P::sub(c, &a, &P::mul(c, &pz, &dd)?)?;
    let (r, _) = P::resultant_prs(c, &d, &q)?;
    let zs = std::slice::from_ref(&z);
    let r = P::poly(c, &r, zs)?;
    let (np, sp) = splitfactor_sqf(c, &r, de, true, Some(&z), false)?;
    for (s, _) in np {
        if P::deg(&P::repoly(c, &s, zs)?) > 0 {
            return Ok(false);
        }
    }
    for (s, _) in sp {
        let s = P::repoly(c, &s, zs)?;
        // Ground roots must account for the full degree, including complex
        // and irrational roots. Factorization avoids real-root isolation.
        let (_, factors) = c.poly_factor_list_pub(&s)?;
        let mut count = 0;
        for (factor, multiplicity) in factors {
            if P::deg(&factor) == 1 {
                let root = c.div_(&c.neg_(&P::nth1(c, &factor, 0)), &P::lc(c, &factor));
                if !matches!(root.as_number(), Some(crate::number::Number::Integer(_))) {
                    return Ok(false);
                }
                count += multiplicity as i64;
            }
        }
        if count != P::deg(&s) {
            return Ok(false);
        }
    }
    Ok(true)
}

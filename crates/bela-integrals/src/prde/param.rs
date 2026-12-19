//! `param_rischDE`: the parametric Risch differential equation in `k(t)`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::Error;
use crate::expr::Context;
use bela_polytools::polymatrix::PolyMatrix;

use super::constraints::{constant_system, prde_linear_constraints};
use super::denom::{prde_normal_denom, prde_special_denom};
use super::poly::param_poly_risch_de;
use super::row_of_polys;
use crate::rde::bound::bound_degree;
use crate::rde::normal::weak_normalizer;
use crate::risch::poly as P;
use crate::risch::split::Frac;
use crate::risch::{DiffExt, RResult, RischError};

/// `param_rischDE(fa, fd, G, DE)`: `(h, A)`, the solutions `h` in `k(t)`
/// and the relations `A` between the constants.
pub fn param_risch_de(
    c: &Context,
    fa: &bela_polytools::poly::Poly,
    fd: &bela_polytools::poly::Poly,
    g: &[Frac],
    de: &mut DiffExt,
) -> RResult<(Vec<Frac>, PolyMatrix)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let m = g.len();
    let (q, (fa, fd)) = weak_normalizer(c, fa, fd, de, None)?;
    let mut gamma = q.clone();
    let g = g
        .iter()
        .map(|(ga, gd)| P::cancel(c, &P::mul(c, &q, ga)?, gd))
        .collect::<crate::error::Result<Vec<_>>>()?;
    let (a, (ba, bd), g, hn) = prde_normal_denom(c, &fa, &fd, &g, de)?;
    gamma = P::mul(c, &gamma, &hn)?;
    let (aa, bb, g, hs) = prde_special_denom(c, &a, &ba, &bd, &g, de, None)?;
    gamma = P::mul(c, &gamma, &hs)?;
    let gg = P::gcd(c, &aa, &bb)?;
    let a = P::quo(c, &aa, &gg)?;
    let b = P::quo(c, &bb, &gg)?;
    let g = g
        .iter()
        .map(|(gia, gid)| P::cancel(c, gia, &P::mul(c, gid, &gg)?))
        .collect::<crate::error::Result<Vec<_>>>()?;
    let (q, mm) = prde_linear_constraints(c, &a, &b, &g, de)?;
    let (mm, _) = constant_system(c, &mm, &c.pm_zeros(mm.rows, 1, ts), de)?;
    let v = c.pm_nullspace(&mm)?;
    if v.is_empty() {
        return Ok((vec![], c.pm_eye(m, ts)));
    }
    let mq = row_of_polys(c, &q, ts)?;
    let mut r = vec![];
    for vj in &v {
        r.push(c.pm_mul(&mq, vj)?.data[0].clone());
    }
    let n = match bound_degree(c, &a, &b, &r, de, None, true) {
        Ok(n) => n,
        // SymPy's temporary bound: solutions of higher degree are missed,
        // so record that an empty answer below is not a proof.
        Err(RischError::Err(Error::NotImplemented(_))) => {
            de.guessed_bounds += 1;
            c.int(5)
        }
        Err(e) => return Err(e),
    };
    let (h, bm) = param_poly_risch_de(c, &a, &b, &r, &n, de)?;
    let mut am = super::row_join_all(c, c.pm_neg(&c.pm_eye(m, ts)), &v)?;
    am = c.pm_row_join(&am, &c.pm_zeros(m, h.len(), ts))?;
    let low = c.pm_row_join(&c.pm_zeros(bm.rows, m, ts), &bm)?;
    am = c.pm_col_join(&am, &low)?;
    let w = c.pm_nullspace(&am)?;
    let nv = h.len();
    let cols = m + nv;
    // `elements = [wl[:m] + wl[-v:] for wl in W]` (with `wl[-0:]` the
    // whole vector), then the first `rows*cols` of them.
    let mut items = vec![];
    for wl in &w {
        items.extend(wl.data[..m].iter().cloned());
        let start = if nv == 0 { 0 } else { wl.data.len() - nv };
        items.extend(wl.data[start..].iter().cloned());
    }
    let rows = w.len();
    let mn = if items.is_empty() {
        c.pm_from_exprs(rows, cols, &[], ts)?
    } else {
        let picked: Vec<_> = (0..rows * cols).map(|k| items[k].clone()).collect();
        c.pm_from_polys(rows, cols, &picked)?
    };
    let nsp = c.pm_nullspace(&mn)?;
    let cm = if nsp.is_empty() {
        c.pm_from_exprs(0, 0, &[], ts)?
    } else {
        let mut ps = vec![];
        for ni in &nsp {
            ps.extend(ni.data.iter().cloned());
        }
        c.pm_from_polys(nsp.len(), nsp[0].rows, &ps)?
    };
    let h = h
        .iter()
        .map(|hk| P::cancel(c, hk, &gamma))
        .collect::<crate::error::Result<Vec<_>>>()?;
    Ok((h, cm))
}

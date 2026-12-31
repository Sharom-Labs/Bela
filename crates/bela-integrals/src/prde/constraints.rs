//! Linear constraints on the constants of a parametric problem, and
//! `constant_system`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;
use bela_polytools::polymatrix::PolyMatrix;

use super::matrix_fn;
use crate::risch::basics::{PolyOrExpr, derivation_basic};
use crate::risch::poly as P;
use crate::risch::split::Frac;
use crate::risch::{DiffExt, RResult};

/// `prde_linear_constraints(a, b, G, DE)`: `(Q, M)`.
pub fn prde_linear_constraints(
    c: &Context,
    _a: &Poly,
    _b: &Poly,
    g: &[Frac],
    de: &mut DiffExt,
) -> RResult<(Vec<Poly>, PolyMatrix)> {
    let t = de.t.clone();
    let m = g.len();
    let mut d = g[0].1.clone();
    for (_, gd) in &g[1..] {
        d = P::lcm(c, &d, gd)?;
    }
    let d = P::to_field(c, &d)?;
    let mut q = vec![];
    for (ga, gd) in g {
        q.push(P::div(c, &P::mul(c, ga, &P::quo(c, &d, gd)?)?, &d)?);
    }
    let mm = if q.iter().all(|(_, r)| P::is_zero(c, r)) {
        c.pm_from_exprs(0, m, &[], std::slice::from_ref(&t))?
    } else {
        let mut n = P::NEG_INF;
        for (_, r) in &q {
            n = n.max(P::deg_in(r, &t)?);
        }
        matrix_fn(
            c,
            (n + 1) as usize,
            m,
            |i, j| P::nth1(c, &q[j].1, i as i64),
            std::slice::from_ref(&t),
        )?
    };
    Ok((q.into_iter().map(|(qi, _)| qi).collect(), mm))
}

/// `poly_linear_constraints(p, d)`: `(q, M)`.
pub fn poly_linear_constraints(
    c: &Context,
    p: &[Poly],
    d: &Poly,
) -> Result<(Vec<Poly>, PolyMatrix)> {
    let m = p.len();
    let qr = p
        .iter()
        .map(|pi| P::div(c, pi, d))
        .collect::<Result<Vec<_>>>()?;
    let mm = if qr.iter().all(|(_, r)| P::is_zero(c, r)) {
        c.pm_from_exprs(0, m, &[], &d.gens)?
    } else {
        let n = qr.iter().map(|(_, r)| P::deg(r)).max().unwrap();
        matrix_fn(
            c,
            (n + 1) as usize,
            m,
            |i, j| P::nth1(c, &qr[j].1, i as i64),
            &d.gens,
        )?
    };
    Ok((qr.into_iter().map(|(q, _)| q).collect(), mm))
}

/// `constant_system(A, u, DE)`: `(B, v)` such that the constant solutions
/// of `A*x == u` are those of `B*x == v`.
pub fn constant_system(
    c: &Context,
    a: &PolyMatrix,
    u: &PolyMatrix,
    de: &mut DiffExt,
) -> RResult<(PolyMatrix, PolyMatrix)> {
    if a.is_empty() {
        return Ok((a.clone(), u.clone()));
    }
    let au = c.pm_row_join(a, u)?;
    let (au, _) = c.pm_rref(&au)?;
    let all_rows: Vec<usize> = (0..au.rows).collect();
    let mut a = c.pm_slice(&au, &all_rows, &(0..au.cols - 1).collect::<Vec<_>>());
    let mut u = c.pm_slice(&au, &all_rows, &[au.cols - 1]);
    let ts = de.t_list.clone();
    let (cols, rows) = (a.cols, a.rows);
    let dd = |x: &PolyOrExpr, de: &mut DiffExt| -> RResult<Expr> {
        // One derivative can take long, and there is one for each entry.
        if bela_par::work::stop_now() {
            return Err(Error::NotImplemented("constant_system: work limit reached".into()).into());
        }
        Ok(derivation_basic(c, x, de, false)?)
    };
    for j in 0..cols {
        for i in 0..rows {
            let aij = a.get(i, j).clone();
            if !P::has_any(c, &aij, &ts) {
                continue;
            }
            let ri = c.pm_slice(&a, &[i], &(0..a.cols).collect::<Vec<_>>());
            let daij = dd(&PolyOrExpr::Poly(aij), de)?;
            let mut items = vec![];
            for e in c.pm_exprs(&ri) {
                let d = dd(&PolyOrExpr::Expr(e), de)?;
                items.push(c.div_(&d, &daij));
            }
            let rm1 = c.pm_from_exprs(ri.rows, ri.cols, &items, &ri.gens)?;
            let ui = u.data[i].clone();
            let um1 = c.div_(&dd(&PolyOrExpr::Poly(ui), de)?, &daij);
            let aj = c.pm_slice(&a, &(0..a.rows).collect::<Vec<_>>(), &[j]);
            a = c.pm_sub(&a, &c.pm_mul(&aj, &rm1)?)?;
            let aj_um1 = c.pm_scale(&aj, &um1)?;
            u = c.pm_sub(&u, &aj_um1)?;
            a = c.pm_col_join(&a, &rm1)?;
            let um = c.pm_from_exprs(1, 1, &[um1], &u.gens.clone())?;
            u = c.pm_col_join(&u, &um)?;
        }
    }
    Ok((a, u))
}

//! The parametric logarithmic derivative problem (the heuristic) and
//! `is_log_deriv_k_t_radical_in_field`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyGcdContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Context, Expr};
use crate::number::{Integer, Number};
use bela_polytools::poly::Poly;
use num_integer::Integer as _;

use crate::risch::basics::{
    PolyOrExpr, big_expr, derivation_of, frac_in, frac_in_pair, ilcm_all, rat_denom,
};
use crate::risch::poly as P;
use crate::risch::residue::{residue_reduce, residue_reduce_derivation};
use crate::risch::split::splitfactor;
use crate::risch::{Case, DiffExt, RResult, RischError, not_impl, value_error};

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// `solve(eqs, c1)` for equations `a_i - c1*b_i`: the unique value of
/// `c1`, or `None` (SymPy's `[]`).
fn solve_c1(c: &Context, eqs: &[(Expr, Expr)]) -> RResult<Option<Expr>> {
    let mut value: Option<Expr> = None;
    for (a, b) in eqs {
        let b = c.cancel(b, &[])?;
        let a = c.cancel(a, &[])?;
        if b.is_zero() {
            if !a.is_zero() {
                return Ok(None);
            }
            continue;
        }
        let v = c.cancel(&c.div_(&a, &b), &[])?;
        match &value {
            None => value = Some(v),
            Some(w) => {
                if !c
                    .cancel(&c.add_(vec![w.clone(), c.neg_(&v)]), &[])?
                    .is_zero()
                {
                    return Ok(None);
                }
            }
        }
    }
    Ok(value)
}

/// Preserve the rational shortcut's integer literals and polynomial value.
/// The general heuristic instead returns symbolic expressions.
pub enum ParametricLogDerivative {
    Rational(Integer, Integer, Poly),
    General(Expr, Expr, Expr),
}

/// `parametric_log_deriv_heu(fa, fd, wa, wd, DE)`: `(n, m, v)` with
/// `n*f == Dv/v + m*w`, or `None`.
pub fn parametric_log_deriv_heu(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    wa: &Poly,
    wd: &Poly,
    de: &mut DiffExt,
) -> RResult<Option<ParametricLogDerivative>> {
    let f = c.div_(&P::ex(c, fa), &P::ex(c, fd));
    let w = c.div_(&P::ex(c, wa), &P::ex(c, wd));
    if is_rational(&f) && is_rational(&w) {
        // Solve n*f = m*w in coprime integers, with v = 1 and n > 0.
        // Both zero is a genuine solution too (master #30180).
        let (n, m) = if f.is_zero() && w.is_zero() {
            (Integer::from(1), Integer::from(0))
        } else {
            let integer = |e: &Expr| match e.as_number() {
                Some(Number::Integer(i)) => i.to_big(),
                _ => unreachable!("a rational's numerator and denominator are integers"),
            };
            let (fp, fq) = c.as_numer_denom(&f);
            let (wp, wq) = c.as_numer_denom(&w);
            let x = integer(&fp) * integer(&wq);
            let y = integer(&wp) * integer(&fq);
            if y == 0.into() {
                return Ok(None);
            }
            let g = x.gcd(&y);
            let (mut n, mut m) = (y / &g, x / &g);
            if n < 0.into() {
                n = -n;
                m = -m;
            }
            (Integer::from_big(n), Integer::from_big(m))
        };
        return Ok(Some(ParametricLogDerivative::Rational(
            n,
            m,
            P::poly_int(c, 1, &de.t)?,
        )));
    }
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let (p, _a) = P::div(c, fa, fd)?;
    let (q, _b) = P::div(c, wa, wd)?;
    let dt = derivation_of(c, &PolyOrExpr::Expr(t.clone()), de, false)?;
    let bb = 0.max(P::deg_in(&dt, &t)? - 1);
    let cc = P::deg_in(&p, &t)?.max(P::deg_in(&q, &t)?);
    if P::deg_in(&q, &t)? > bb {
        let eqs: Vec<(Expr, Expr)> = (bb + 1..=cc)
            .map(|i| (P::nth1(c, &p, i), P::nth1(c, &q, i)))
            .collect();
        let Some(s) = solve_c1(c, &eqs)? else {
            return Ok(None);
        };
        if !is_rational(&s) {
            return Ok(None);
        }
        let (mn, nn) = c.as_numer_denom(&s);
        let mp = P::poly(c, &mn, &q.gens)?;
        let np = P::poly(c, &nn, &q.gens)?;
        let nfmwa = P::sub(
            c,
            &P::mul(c, &P::mul(c, &np, fa)?, wd)?,
            &P::mul(c, &P::mul(c, &mp, wa)?, fd)?,
        )?;
        let nfmwd = P::mul(c, fd, wd)?;
        return finish(c, &nfmwa, &nfmwd, de, &nn, &mn);
    }
    if P::deg_in(&p, &t)? > bb {
        return Ok(None);
    }
    let lf = P::lc(c, &P::repoly(c, fd, ts)?);
    let lw = P::lc(c, &P::repoly(c, wd, ts)?);
    let lc = c.poly_lcm(&lf, &lw, &[])?;
    let l = P::mul(
        c,
        &P::lcm(c, &P::monic(c, fd)?, &P::monic(c, wd)?)?,
        &P::poly(c, &lc, ts)?,
    )?;
    let (ln, ls) = splitfactor(c, &l, de, false, None)?;
    let z = P::mul(c, &ls, &P::gcd(c, &ln, &P::diff_in(c, &ln, &t)?)?)?;
    if P::deg_in(&z, &t)? < 1 {
        // Vacuous residue equations do not prove that no solution exists.
        if de.case == Case::Base {
            if P::is_zero(c, &q) {
                if !P::is_zero(c, &p) {
                    return Ok(None);
                }
            } else {
                let ratio = if P::is_zero(c, &p) {
                    c.zero()
                } else {
                    let left = P::mul(c, &p, &P::poly(c, &P::lc(c, &q), ts)?)?;
                    let right = P::mul(c, &q, &P::poly(c, &P::lc(c, &p), ts)?)?;
                    if !P::is_zero(c, &P::sub(c, &left, &right)?) {
                        return Ok(None);
                    }
                    c.cancel(&c.div_(&P::lc(c, &p), &P::lc(c, &q)), &[])?
                };
                if !is_rational(&ratio) {
                    return Ok(None);
                }
                let (mn, nn) = c.as_numer_denom(&ratio);
                let num = P::sub(
                    c,
                    &P::mul(c, &P::mul(c, &P::poly(c, &nn, ts)?, fa)?, wd)?,
                    &P::mul(c, &P::mul(c, &P::poly(c, &mn, ts)?, wa)?, fd)?,
                )?;
                return finish(c, &num, &P::mul(c, fd, wd)?, de, &nn, &mn);
            }
        }
        return Err(not_impl(
            "parametric_log_deriv_heu() heuristic failed: the full parametric logarithmic derivative problem (using the structure theorems) is not yet implemented.",
        ));
    }
    let (_u1, r1) = P::div(c, &P::mul(c, fa, &P::quo(c, &l, fd)?)?, &z)?;
    let (_u2, r2) = P::div(c, &P::mul(c, wa, &P::quo(c, &l, wd)?)?, &z)?;
    let eqs: Vec<(Expr, Expr)> = (0..P::deg_in(&z, &t)?)
        .map(|i| (P::nth1(c, &r1, i), P::nth1(c, &r2, i)))
        .collect();
    let Some(s) = solve_c1(c, &eqs)? else {
        return Ok(None);
    };
    if !is_rational(&s) {
        return Ok(None);
    }
    let (mn, nn) = c.as_numer_denom(&s);
    let nfmwa = P::sub(
        c,
        &P::mul(c, &P::mul(c, &P::poly(c, &nn, ts)?, fa)?, wd)?,
        &P::mul(c, &P::mul(c, &P::poly(c, &mn, ts)?, wa)?, fd)?,
    )?;
    let nfmwd = P::mul(c, fd, wd)?;
    finish(c, &nfmwa, &nfmwd, de, &nn, &mn)
}

fn finish(
    c: &Context,
    nfmwa: &Poly,
    nfmwd: &Poly,
    de: &mut DiffExt,
    nn: &Expr,
    mn: &Expr,
) -> RResult<Option<ParametricLogDerivative>> {
    let Some((q, v)) = is_log_deriv_k_t_radical_in_field(c, nfmwa, nfmwd, de, None, None)? else {
        return Ok(None);
    };
    if q.is_zero() || v.is_zero() {
        return Ok(None);
    }
    Ok(Some(ParametricLogDerivative::General(
        c.mul_(vec![q.clone(), nn.clone()]),
        c.mul_(vec![q, mn.clone()]),
        v,
    )))
}

/// `parametric_log_deriv(fa, fd, wa, wd, DE)`: the heuristic, and where it
/// can't decide, the whole problem ([`super::radical`]).
pub fn parametric_log_deriv(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    wa: &Poly,
    wd: &Poly,
    de: &mut DiffExt,
) -> RResult<Option<(Expr, Expr, Expr)>> {
    let heuristic = match parametric_log_deriv_heu(c, fa, fd, wa, wd, de) {
        Err(RischError::Err(crate::Error::NotImplemented(_))) => {
            let f = c.div_(&P::ex(c, fa), &P::ex(c, fd));
            let w = c.div_(&P::ex(c, wa), &P::ex(c, wd));
            return super::radical::parametric_log_deriv_full(c, &f, &w, de);
        }
        decided => decided?,
    };
    Ok(heuristic.map(|r| match r {
        ParametricLogDerivative::Rational(n, m, v) => (c.integer(n), c.integer(m), P::ex(c, &v)),
        ParametricLogDerivative::General(n, m, v) => (n, m, v),
    }))
}

/// `is_log_deriv_k_t_radical_in_field(fa, fd, DE, case, z)`: `(n, u)`
/// with `n*f == Du/u`, or `None`.
pub fn is_log_deriv_k_t_radical_in_field(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    de: &mut DiffExt,
    case: Option<&str>,
    z: Option<&Expr>,
) -> RResult<Option<(Expr, Expr)>> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let (fa, fd) = P::cancel(c, fa, fd)?;
    let _ = splitfactor(c, &fd, de, false, None)?;
    let z = crate::given_or_dummy(c, z, "z")?;
    let (h, b) = residue_reduce(c, &fa, &fd, de, Some(&z), true)?;
    if !b {
        return Ok(None);
    }
    let mut roots = vec![];
    for (i, _) in &h {
        let rs = P::real_roots(c, i)?;
        if rs.len() as i64 != P::deg(i) || !rs.iter().all(is_rational) {
            return Ok(None);
        }
        roots.push(rs);
    }
    let mut residueterms: Vec<(Expr, Expr)> = vec![];
    for (j, (_, hj)) in h.iter().enumerate() {
        for i in &roots[j] {
            residueterms.push((c.subs(&P::ex(c, hj), &z, i)?, i.clone()));
        }
    }
    let rd = residue_reduce_derivation(c, &h, de, &z)?;
    let p = c.cancel(
        &c.add_(vec![c.div_(&P::ex(c, &fa), &P::ex(c, &fd)), c.neg_(&rd)]),
        &[],
    )?;
    let Some(p) = P::as_poly(c, &p, ts)? else {
        return Ok(None);
    };
    if P::deg_in(&p, &t)? >= 1.max(P::deg_in(&de.d, &t)?) {
        return Ok(None);
    }
    let case = match case {
        None | Some("auto") => de.case,
        Some(s) => match Case::from_name(s) {
            Some(k) => k,
            None => {
                return Err(value_error(format!(
                    "case must be one of {{'primitive', 'exp', 'tan', 'base', 'auto'}}, not {s}"
                )));
            }
        },
    };
    let (n, u) = match case {
        Case::Exp => {
            let dt = derivation_of(c, &PolyOrExpr::Expr(t.clone()), de, false)?;
            let (wa, wd) = P::cancel(c, &dt, &P::poly1(c, &t, &t)?)?;
            let a = de.with_decrement(|de| -> RResult<_> {
                let lt = de.t.clone();
                let (pa, pd) = frac_in(c, &P::ex(c, &p), &lt, true, false)?;
                let (wa, wd) = frac_in_pair(c, &wa, &wd, &lt, false)?;
                parametric_log_deriv(c, &pa, &pd, &wa, &wd, de)
            })?;
            let Some((n, e, u)) = a else {
                return Ok(None);
            };
            (n, c.mul_(vec![u, c.pow_(&t, &e)]))
        }
        Case::Primitive => {
            let a = de.with_decrement(|de| -> RResult<_> {
                let lt = de.t.clone();
                let (pa, pd) = frac_in(c, &P::ex(c, &p), &lt, false, false)?;
                is_log_deriv_k_t_radical_in_field(c, &pa, &pd, de, None, None)
            })?;
            let Some((n, u)) = a else {
                return Ok(None);
            };
            (n, u)
        }
        Case::Base => {
            if !c.poly_is_sqf(&fd)? || P::deg(&fa) >= P::deg(&fd) {
                return Ok(None);
            }
            let n = ilcm_all(residueterms.iter().map(|(_, i)| rat_denom(c, i)));
            let ne = big_expr(c, n);
            let u = c.mul_(
                residueterms
                    .iter()
                    .map(|(i, j)| c.pow_(i, &c.mul_(vec![j.clone(), ne.clone()])))
                    .collect(),
            );
            return Ok(Some((ne, u)));
        }
        Case::Tan => {
            return Err(not_impl(
                "The hypertangent case is not yet implemented for is_log_deriv_k_t_radical_in_field()",
            ));
        }
        other => {
            return Err(value_error(format!(
                "The {} case is not supported in this function.",
                other.name()
            )));
        }
    };
    let mut dens: Vec<num_bigint::BigInt> =
        residueterms.iter().map(|(_, j)| rat_denom(c, j)).collect();
    let nb = match n.as_number() {
        Some(Number::Integer(i)) => i.to_big(),
        _ => return Err(value_error("Inexact division")),
    };
    dens.push(nb.clone());
    let common = ilcm_all(dens);
    let ce = big_expr(c, common.clone());
    let m = &common / &nb;
    if &m * &nb != common {
        return Err(value_error("Inexact division"));
    }
    let me = big_expr(c, m);
    let rest = c.mul_(
        residueterms
            .iter()
            .map(|(i, j)| c.pow_(i, &c.mul_(vec![j.clone(), ce.clone()])))
            .collect(),
    );
    let u = c.cancel(&c.mul_(vec![c.pow_(&u, &me), rest]), &[])?;
    Ok(Some((ce, u)))
}

//! `primitive_element` and `to_number_field`
//! (`sympy/polys/numberfields/subfield.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use num_traits::{One as _, Zero as _};
use bela_polys::anp::AlgDom;
use bela_polys::densebasic::dup_convert;
use bela_polys::domain::{Coef, Dom};
use bela_polys::factorization::{dup_factor_list, dup_sqf_norm};

use super::{AlgBase, AlgNum, Q, canonicalize, from_coefs, to_coefs};
use crate::Result;
use crate::error::Error;
use crate::expr::{Context, Expr};
use crate::minpoly::MinpolyDomain;
use crate::poly::{dom_coef_to_expr, poly_err};

/// The expression of a polynomial over a domain in `x`.
fn poly_expr(c: &Context, f: &[Coef], k: &Dom, x: &Expr) -> Expr {
    let n = f.len();
    let terms = f
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_zero())
        .map(|(i, a)| {
            let e = (n - 1 - i) as i64;
            c.mul_(vec![dom_coef_to_expr(c, a, k), c.pow_(x, &c.int(e))])
        })
        .collect();
    c.add_(terms)
}

/// `factor_list(g, extension=ext)` followed by `_choose_factor(factors,
/// x, theta)`: the factor of `g` over `K` with the root `theta`.
fn choose_factor(c: &Context, g: &[Q], k: &Arc<AlgDom>, theta: &Expr) -> Result<Vec<Coef>> {
    let kd = Dom::Alg(k.clone());
    let gk = dup_convert(&to_coefs(g), &Dom::QQ, &kd);
    let (_, factors) = dup_factor_list(&gk, &kd).map_err(poly_err)?;
    let x = c.dummy(Some("x"), &[], None)?;
    let exprs: Vec<Expr> = factors
        .iter()
        .map(|(f, _)| poly_expr(c, f, &kd, &x))
        .collect();
    let dom = MinpolyDomain { symbols: vec![] };
    let i = c.minpoly_choose_factor(&exprs, &x, theta, &dom)?;
    Ok(factors[i].0.clone())
}

pub(crate) fn primitive_element(c: &Context, exts: &[Expr]) -> Result<(Vec<Q>, Vec<i64>)> {
    primitive_element_steps(c, exts).map(|(g, coeffs, _)| (g, coeffs))
}

/// One adjunction of [`primitive_element`]: the field `L = QQ<ext>` and
/// the generator of `ext` in it, the factor `F` over `L` of the previous
/// primitive element's minimal polynomial with that element as a root, and
/// the shift `s` of the new primitive element `theta + s*ext`.
struct Step {
    k: Arc<AlgDom>,
    ext: Vec<Q>,
    factor: Vec<Coef>,
    s: i64,
}

/// The coefficients, multipliers and per-extension steps.
type Steps = (Vec<Q>, Vec<i64>, Vec<Option<Step>>);

/// SymPy infers a coefficient domain before canonicalizing a primitive
/// minimal polynomial. For parameterized radicals its leading coefficient
/// may have undecidable sign. Do not force QQ first and turn that source
/// truth-value error into a later polynomial-division failure.
fn check_canonical_sign(c: &Context, extension: &Expr) -> Result<()> {
    if c.free_symbols(extension).is_empty() {
        return Ok(());
    }
    let (polynomial, x) = c.minimal_polynomial(extension, None, true, None)?;
    if let Ok(poly) = c.poly_from_expr(&polynomial, &[x])? {
        let (_, primitive) =
            bela_polys::densetools::dup_primitive(poly.rep.leaf(), &poly.dom).map_err(poly_err)?;
        if let Some(lc) = primitive.first() {
            let lc = dom_coef_to_expr(c, lc, &poly.dom);
            if c.is_lt(&lc, &c.zero()).is_none() {
                return Err(Error::RelationalTruth(c.relational(
                    crate::Compound::StrictLessThan,
                    &lc,
                    &c.zero(),
                )?));
            }
        }
    }
    Ok(())
}

fn primitive_element_steps(c: &Context, exts: &[Expr]) -> Result<Steps> {
    if exts.is_empty() {
        return Err(Error::InvalidArgument(
            "Cannot compute primitive element for empty extension".into(),
        ));
    }
    let mut theta = exts[0].clone();
    let mut coeffs = vec![1];
    check_canonical_sign(c, &theta)?;
    let mut g = c.nf_minpoly(&theta)?;
    let mut steps = vec![];
    for ext in &exts[1..] {
        if matches!(
            ext.as_number(),
            Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
        ) {
            coeffs.push(0);
            steps.push(None);
            continue;
        }
        check_canonical_sign(c, ext)?;
        let a = c.algnum_new(AlgBase::Expr(ext.clone()), None, None)?;
        let k = c.algnum_field(&a);
        let gk = choose_factor(c, &g, &k, &theta)?;
        let (s, _, r) = dup_sqf_norm(&gk, &k).map_err(poly_err)?;
        g = from_coefs(r);
        theta = c.add_(vec![theta, c.mul_(vec![c.int(s), ext.clone()])]);
        coeffs.push(s);
        let ext = k.from_list(a.rep.clone());
        steps.push(Some(Step {
            k,
            ext,
            factor: gk,
            s,
        }));
    }
    Ok((canonicalize(&g), coeffs, steps))
}

/// Each element of `exts` as a polynomial in the primitive element (its
/// coefficients, highest degree first, without leading zeros), through
/// the adjunctions: in `T = L[y]/F(y)`, with `y` the previous primitive
/// element, the powers of `theta' = y + s*ext` are a basis over `QQ`, so
/// the coordinates of `ext` and `y` in it are those of a linear system.
/// `None` when the degrees do not match up (then nothing is assumed).
fn reps_by_adjunction(rationals: &[Option<Q>], steps: &[Option<Step>]) -> Option<Vec<Vec<Q>>> {
    // reps[i]: exts[i] as a polynomial in the current primitive element.
    let mut reps: Vec<Vec<Q>> = vec![match &rationals[0] {
        Some(q) => vec![q.clone()],
        None => vec![Q::one(), Q::zero()],
    }];
    for (step, q) in steps.iter().zip(&rationals[1..]) {
        let Some(Step { k, ext, factor, s }) = step else {
            reps.push(vec![q.clone()?]);
            continue;
        };
        let kd = Dom::Alg(k.clone());
        let (d, m) = (factor.len().checked_sub(1)?, k.degree());
        let n = d * m;
        let rem = |f: &[Coef]| bela_polys::densearith::dup_rem(f, factor, &kd).ok();
        // The coordinates over the basis y^i ext^j of an element of T.
        let flat = |v: &[Coef]| -> Option<Vec<Q>> {
            let mut out = vec![Q::zero(); n];
            for (i, a) in v.iter().rev().enumerate() {
                let Coef::Alg(a) = a else { return None };
                for (j, x) in a.iter().rev().enumerate() {
                    *out.get_mut(i * m + j)? = x.clone();
                }
            }
            Some(out)
        };
        let alg = |a: Vec<Q>| Coef::Alg(Arc::new(a));
        let shift = vec![
            alg(vec![Q::one()]),
            alg(k.mul(&AlgDom::from_rat(Q::from_integer((*s).into())), ext)),
        ];
        let mut power = vec![alg(vec![Q::one()])];
        let mut columns = Vec::with_capacity(n);
        for _ in 0..n {
            columns.push(flat(&power)?);
            power = rem(&bela_polys::densearith::dup_mul(&power, &shift, &kd))?;
        }
        let mut targets = Vec::with_capacity(reps.len() + 1);
        for r in &reps {
            let in_t: Vec<Coef> = r.iter().map(|x| alg(AlgDom::from_rat(x.clone()))).collect();
            targets.push(flat(&rem(&in_t)?)?);
        }
        targets.push(flat(&[alg(ext.clone())])?);
        let solved = solve_columns(&columns, &targets)?;
        reps = solved
            .into_iter()
            .map(|mut c| {
                c.reverse();
                let lead = c.iter().position(|x| !x.is_zero()).unwrap_or(c.len());
                c.split_off(lead)
            })
            .collect();
    }
    Some(reps)
}

/// The solutions `x` of `A x = b` for each `b`, where `A` (square, given
/// by columns) is invertible; `None` if it is singular.
fn solve_columns(columns: &[Vec<Q>], targets: &[Vec<Q>]) -> Option<Vec<Vec<Q>>> {
    let n = columns.len();
    // Rows of [A | b1 b2 ...].
    let mut rows: Vec<Vec<Q>> = (0..n)
        .map(|i| {
            columns
                .iter()
                .map(|col| col[i].clone())
                .chain(targets.iter().map(|t| t[i].clone()))
                .collect()
        })
        .collect();
    for col in 0..n {
        let p = (col..n).find(|&i| !rows[i][col].is_zero())?;
        rows.swap(col, p);
        let inv = rows[col][col].recip();
        for x in rows[col].iter_mut() {
            *x *= &inv;
        }
        let pivot = rows[col].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == col || row[col].is_zero() {
                continue;
            }
            let f = row[col].clone();
            for (x, p) in row.iter_mut().zip(&pivot).skip(col) {
                if !p.is_zero() {
                    *x -= &f * p;
                }
            }
        }
    }
    Some(
        (0..targets.len())
            .map(|t| rows.iter().map(|row| row[n + t].clone()).collect())
            .collect(),
    )
}

/// `primitive_element(extension, ex=True)`: also each element of the
/// extension as a polynomial in the primitive element (its coefficients,
/// highest degree first, without leading zeros).
pub(crate) fn primitive_element_ex(c: &Context, exts: &[Expr]) -> Result<PrimitiveEx> {
    let rationals: Vec<Option<Q>> = exts.iter().map(|e| c.nf_rational(e).ok()).collect();
    let rep_of = |q: &Q| if q.is_zero() { vec![] } else { vec![q.clone()] };
    if !exts.is_empty() && rationals.iter().all(Option::is_some) {
        let reps = rationals
            .iter()
            .map(|q| rep_of(q.as_ref().expect("rational")))
            .collect();
        return Ok((vec![Q::one(), Q::zero()], vec![0; exts.len()], reps));
    }
    let (minpoly, coeffs, steps) = primitive_element_steps(c, exts)?;
    if let Some(reps) = reps_by_adjunction(&rationals, &steps) {
        let reps = reps
            .into_iter()
            .zip(&rationals)
            .map(|(r, q)| q.as_ref().map_or(r, rep_of))
            .collect();
        return Ok((minpoly, coeffs, reps));
    }
    let root = c.nf_combination(&coeffs, exts);
    let theta = c.algnum_new(AlgBase::Pair(minpoly.clone(), root), None, None)?;
    let mut reps = vec![];
    for (e, q) in exts.iter().zip(&rationals) {
        if let Some(q) = q {
            reps.push(rep_of(q));
            continue;
        }
        let a = c.algnum_new(AlgBase::Expr(e.clone()), None, None)?;
        let cs = c.nf_field_isomorphism(&a, &theta, true)?.ok_or_else(|| {
            Error::Polynomial("primitive_element: an element outside the field".into())
        })?;
        reps.push(cs);
    }
    Ok((minpoly, coeffs, reps))
}

/// The minimal polynomial, coefficients and representations of
/// `primitive_element(ex=True)`.
pub type PrimitiveEx = (Vec<Q>, Vec<i64>, Vec<Vec<Q>>);

pub(crate) fn to_number_field(
    c: &Context,
    exts: &[Expr],
    theta: Option<AlgNum>,
    alias: Option<Expr>,
) -> Result<AlgNum> {
    let (minpoly, coeffs) = primitive_element(c, exts)?;
    let root = c.nf_combination(&coeffs, exts);
    let Some(theta) = theta else {
        return c.algnum_new(AlgBase::Pair(minpoly, root), None, alias);
    };
    let a = c.algnum_new(AlgBase::Pair(minpoly, root.clone()), None, None)?;
    match c.nf_field_isomorphism(&a, &theta, true)? {
        Some(cs) => {
            let cs = cs
                .iter()
                .map(|q| crate::poly::coef_to_expr(c, &Coef::Rat(q.clone())))
                .collect();
            c.algnum_new(AlgBase::Num(theta), Some(cs), alias)
        }
        None => Err(Error::Polynomial(format!(
            "IsomorphismFailed: {} is not in a subfield of {}",
            crate::display::to_str(&root),
            crate::display::to_str(&theta.root)
        ))),
    }
}

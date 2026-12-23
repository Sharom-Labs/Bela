//! `sympy/solvers/ode/riccati.py`: rational solutions of Riccati
//! equations (`1st_rational_riccati`), after Kovacic's algorithm as
//! SymPy implements it.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiArithmeticContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyCancellationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod linearization;

use super::problem::OdeProblem;
use super::single::Matched;
use super::util::*;
use crate::build::predicates::ExprKind;
use crate::expr::{Context, Expr, Func};
use crate::function::FunctionHead;
use crate::{Error, Result};
use num_rational::BigRational;
use num_traits::Zero as _;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polytools::poly::coef_to_expr;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;
use bela_polytools::roots::RootsOpts;

/// `(key, value)` pairs, in order.
type Pairs = Vec<(Expr, Expr)>;

/// `riccati_normal(w, x, b1, b2)`.
pub fn riccati_normal(c: &Context, w: &Expr, x: &Expr, b1: &Expr, b2: &Expr) -> Result<Expr> {
    Ok(add(
        c,
        vec![
            m2(c, &neg(c, b2), w),
            neg(c, &div(c, &diff(c, b2, x)?, &m2(c, &int(c, 2), b2))),
            neg(c, &div(c, b1, &int(c, 2))),
        ],
    ))
}

/// `riccati_inverse_normal(y, x, b1, b2, bp)`.
pub fn riccati_inverse_normal(
    c: &Context,
    y: &Expr,
    x: &Expr,
    b1: &Expr,
    b2: &Expr,
    bp: Option<&Expr>,
) -> Result<Expr> {
    let bp = match bp {
        Some(b) => b.clone(),
        None => default_bp(c, x, b1, b2)?,
    };
    Ok(a2(c, &div(c, &neg(c, y), b2), &bp))
}

fn default_bp(c: &Context, x: &Expr, b1: &Expr, b2: &Expr) -> Result<Expr> {
    Ok(sub(
        c,
        &div(
            c,
            &neg(c, &diff(c, b2, x)?),
            &m2(c, &int(c, 2), &powi(c, b2, 2)),
        ),
        &div(c, b1, &m2(c, &int(c, 2), b2)),
    ))
}

/// The `a` of the normal form `w' + w**2 = a`.
fn normal_a(c: &Context, x: &Expr, b0: &Expr, b1: &Expr, b2: &Expr) -> Result<Expr> {
    let db2 = diff(c, b2, x)?;
    Ok(add(
        c,
        vec![
            m2(c, &neg(c, b0), b2),
            div(c, &powi(c, b1, 2), &int(c, 4)),
            neg(c, &div(c, &diff(c, b1, x)?, &int(c, 2))),
            div(
                c,
                &m2(c, &int(c, 3), &powi(c, &db2, 2)),
                &m2(c, &int(c, 4), &powi(c, b2, 2)),
            ),
            div(c, &m2(c, b1, &db2), &m2(c, &int(c, 2), b2)),
            neg(c, &div(c, &diffn(c, b2, x, 2)?, &m2(c, &int(c, 2), b2))),
        ],
    ))
}

/// `riccati_reduced(eq, f, x)`: the normal form, or `None` (`False`).
pub fn riccati_reduced(
    c: &Context,
    eq_: &Expr,
    f: &FunctionHead,
    x: &Expr,
) -> Result<Option<Expr>> {
    let Some([b0, b1, b2]) = match_riccati(c, eq_, f, x)? else {
        return Ok(None);
    };
    let a = normal_a(c, x, &b0, &b1, &b2)?;
    let fx = apply(c, f, std::slice::from_ref(x))?;
    Ok(Some(add(
        c,
        vec![diff(c, &fx, x)?, powi(c, &fx, 2), neg(c, &a)],
    )))
}

/// `match_riccati(eq, f, x)`: `[b0, b1, b2]` of `f' = b0 + b1*f + b2*f**2`
/// with rational coefficients in `x`, or `None`.
pub fn match_riccati(
    c: &Context,
    eq: &Expr,
    f: &FunctionHead,
    x: &Expr,
) -> Result<Option<[Expr; 3]>> {
    let eq = if is_eq(eq) {
        sub(c, &lhs(eq), &rhs(eq))
    } else {
        eq.clone()
    };
    let fx = apply(c, f, std::slice::from_ref(x))?;
    let df = diff(c, &fx, x)?;
    let eq = collect(c, &expand(c, &eq)?, std::slice::from_ref(&fx), None)?;
    let cf = coeff(c, &eq, &df);
    if cf.is_zero() || !is_add(&eq) {
        return Ok(None);
    }
    let terms = args(&eq)
        .iter()
        .map(|t| cancel(c, &div(c, t, &cf)))
        .collect::<Result<Vec<_>>>()?;
    let eq = collect(c, &add(c, terms), std::slice::from_ref(&fx), None)?;
    let b1 = neg(c, &coeff(c, &eq, &fx));
    let b2 = neg(c, &coeff(c, &eq, &powi(c, &fx, 2)));
    let b0 = expand(
        c,
        &add(
            c,
            vec![
                df,
                neg(c, &m2(c, &b1, &fx)),
                neg(c, &m2(c, &b2, &powi(c, &fx, 2))),
                neg(c, &eq),
            ],
        ),
    )?;
    let funcs = [b0, b1, b2];
    for e in &funcs {
        if atoms_where(e, is_symbol).len() > 1 || !atoms_where(e, is_float_lit).is_empty() {
            return Ok(None);
        }
    }
    let [b0, b1, b2] = &funcs;
    let has_f = has_where(b0, |n| head(n).is_some_and(|h| h.id() == f.id()));
    let rational = |e: &Expr| {
        c.is_expr_kind(e, std::slice::from_ref(x), ExprKind::RationalFunction) == Some(true)
    };
    if has_f || b2.is_zero() || !rational(b0) || !rational(b1) || !rational(b2) {
        return Ok(None);
    }
    Ok(Some(funcs))
}

// -- polynomials --

/// `Poly(e, x, extension=True)`.
pub fn pext(c: &Context, e: &Expr, x: &Expr) -> Result<Poly> {
    let opts = PolyOpts {
        extension: true,
        ..PolyOpts::with_gens(std::slice::from_ref(x))
    };
    c.poly_new_opts(e, &opts)
}

/// `Poly(e, x)`.
fn pzz(c: &Context, e: &Expr, x: &Expr) -> Result<Poly> {
    c.poly_new(e, std::slice::from_ref(x), None)
}

/// `p.degree()` (`None` for the zero polynomial, SymPy's `-oo`).
fn degree(c: &Context, p: &Poly) -> Option<i64> {
    c.poly_degree(p, 0)
}

/// `f.transform(p, q)`: `q**n * f(p/q)`.
fn transform(c: &Context, f: &Poly, p: &Poly, q: &Poly) -> Result<Poly> {
    let (p, q) = c.poly_unify(p, q)?;
    let (f, p) = c.poly_unify(f, &p)?;
    let (f, q) = c.poly_unify(&f, &q)?;
    let (Dmp::L(fr), Dmp::L(pr), Dmp::L(qr)) = (&f.rep, &p.rep, &q.rep) else {
        return Err(Error::InvalidArgument(
            "univariate polynomial expected".into(),
        ));
    };
    let g = bela_polys::densetools::dup_transform(fr, pr, qr, &f.dom);
    Ok(c.poly_per(&f, Dmp::L(g)))
}

/// `f * g` for a poly and an expression in its generators.
fn pmul_expr(c: &Context, f: &Poly, g: &Expr) -> Result<Poly> {
    let gp = c.poly_new(g, &f.gens, None)?;
    c.poly_mul2(f, &gp)
}

/// `f.cancel(g, include=True)`.
fn cancel_include(c: &Context, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
    c.poly_cancel_include(f, g)
}

/// `p.subs(x, v)` (`Poly._eval_subs`): evaluation at the generator `x`
/// for a number `v`, else the expression's substitution (`x` need not be
/// a generator of `p`: then nothing is evaluated at its first one).
fn psubs(c: &Context, p: &Poly, x: &Expr, v: &Expr) -> Result<Expr> {
    if let Some(i) = p.gens.iter().position(|g| g == x)
        && crate::assume::is_number(v)
    {
        return match c.poly_eval(p, i, v)? {
            Ok(q) => Ok(c.poly_as_expr(&q)),
            Err(e) => Ok(e),
        };
    }
    c.subs(&c.poly_as_expr(p), x, v)
}

/// `val_at_inf(num, den, x)`: `None` stands for an infinity.
pub fn val_at_inf(c: &Context, num: &Poly, den: &Poly) -> Option<i64> {
    match (degree(c, den), degree(c, num)) {
        (Some(d), Some(n)) => Some(d - n),
        _ => None,
    }
}

/// `den.degree(x) - num.degree(x)` with SymPy's infinite degree of zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ValInf {
    Finite(i64),
    /// `oo`: the numerator is zero.
    Oo,
    /// `-oo`: the denominator is zero.
    NegOo,
    /// `nan`: both are zero.
    Nan,
}

/// `val_at_inf(num, den, x)`, failing as `Poly.degree(x)` does when `x`
/// is not a generator.
fn val_at_inf_x(c: &Context, num: &Poly, den: &Poly, x: &Expr) -> Result<ValInf> {
    let level = |p: &Poly| {
        p.gens.iter().position(|g| g == x).ok_or_else(|| {
            Error::Polynomial(format!(
                "a valid generator expected, got {}",
                crate::display::to_str(x)
            ))
        })
    };
    let d = c.poly_degree(den, level(den)?);
    let n = c.poly_degree(num, level(num)?);
    Ok(match (d, n) {
        (Some(d), Some(n)) => ValInf::Finite(d - n),
        (Some(_), None) => ValInf::Oo,
        (None, Some(_)) => ValInf::NegOo,
        (None, None) => ValInf::Nan,
    })
}

/// `check_necessary_conds(val_inf, muls)`.
pub fn check_necessary_conds(val_inf: i64, muls: &[i64]) -> bool {
    (val_inf >= 2 || (val_inf <= 0 && val_inf % 2 == 0))
        && muls.iter().all(|m| *m == 1 || (m % 2 == 0 && *m >= 2))
}

/// `inverse_transform_poly(num, den, x)`: `x -> 1/x`.
pub fn inverse_transform_poly(
    c: &Context,
    num: &Poly,
    den: &Poly,
    x: &Expr,
) -> Result<(Poly, Poly)> {
    let one = pzz(c, &c.one(), x)?;
    let xpoly = pzz(c, x, x)?;
    let pwr = val_at_inf_x(c, num, den, x)?;
    let (mut num, mut den) = (num.clone(), den.clone());
    match pwr {
        // A zero numerator stays as it is.
        ValInf::Oo => {}
        ValInf::Finite(pwr) if pwr >= 0 => {
            if !c.poly_as_expr(&num).is_zero() {
                num = pmul_expr(c, &transform(c, &num, &one, &xpoly)?, &powi(c, x, pwr))?;
                den = transform(c, &den, &one, &xpoly)?;
            }
        }
        ValInf::Finite(pwr) => {
            num = transform(c, &num, &one, &xpoly)?;
            den = pmul_expr(c, &transform(c, &den, &one, &xpoly)?, &powi(c, x, -pwr))?;
        }
        // The zero denominator times `x**oo` stays zero.
        ValInf::NegOo => {
            num = transform(c, &num, &one, &xpoly)?;
            den = transform(c, &den, &one, &xpoly)?;
        }
        ValInf::Nan => return Err(Error::Type("Invalid NaN comparison".into())),
    }
    cancel_include(c, &num, &den)
}

/// `limit_at_inf(num, den, x)`.
pub fn limit_at_inf(c: &Context, num: &Poly, den: &Poly, x: &Expr) -> Result<Expr> {
    let pwr = match val_at_inf_x(c, num, den, x)? {
        ValInf::Finite(v) => -v,
        ValInf::Oo => -1,
        ValInf::NegOo => 1,
        ValInf::Nan => return Err(Error::Type("Invalid NaN comparison".into())),
    };
    let q = div(c, &c.poly_lc(num), &c.poly_lc(den));
    if pwr > 0 {
        Ok(m2(
            c,
            &c.special(crate::expr::Special::Infinity),
            &f1(c, Func::Sign, &q)?,
        ))
    } else if pwr == 0 {
        Ok(q)
    } else {
        Ok(c.zero())
    }
}

fn quarter_check(c: &Context, r: &Expr) -> Result<Vec<Vec<Expr>>> {
    if *r != rat(c, -1, 4) {
        let s = sqrt(c, &a2(c, &c.one(), &m2(c, &int(c, 4), r)));
        return Ok(vec![
            vec![div(c, &a2(c, &c.one(), &s), &int(c, 2))],
            vec![div(c, &sub(c, &c.one(), &s), &int(c, 2))],
        ]);
    }
    Ok(vec![vec![rat(c, 1, 2)]])
}

/// `construct_c_case_1(num, den, x, pole)`.
pub fn construct_c_case_1(
    c: &Context,
    num: &Poly,
    den: &Poly,
    x: &Expr,
    pole: &Expr,
) -> Result<Vec<Vec<Expr>>> {
    let sq = pext(c, &powi(c, &sub(c, x, pole), 2), x)?;
    let (num1, den1) = cancel_include(c, &c.poly_mul2(num, &sq)?, den)?;
    let r = div(c, &psubs(c, &num1, x, pole)?, &psubs(c, &den1, x, pole)?);
    quarter_check(c, &r)
}

/// The value of a Laurent series dict at a key (`0` when missing is an
/// error in SymPy; here `KeyError`).
fn ser_get(ser: &[(i64, Expr)], k: i64) -> Result<Expr> {
    ser.iter()
        .find(|(a, _)| *a == k)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| Error::Key(k.to_string()))
}

/// `construct_c_case_2(num, den, x, pole, mul)`: one or two vectors.
pub fn construct_c_case_2(
    c: &Context,
    num: &Poly,
    den: &Poly,
    x: &Expr,
    pole: &Expr,
    mul_: i64,
) -> Result<Vec<Vec<Expr>>> {
    let ri = (mul_ / 2) as usize;
    let ser = rational_laurent_series(c, num, den, x, Some(pole), mul_, 6)?;
    let mut cplus = vec![c.zero(); ri];
    cplus[ri - 1] = sqrt(c, &ser_get(&ser, 2 * ri as i64)?);
    let mut s = ri as i64 - 1;
    let mut sm = c.zero();
    let two = int(c, 2);
    let mut si = ri as i64 - 1;
    while si > 0 {
        s = si;
        sm = c.zero();
        for j in (si + 1)..(ri as i64) {
            sm = a2(
                c,
                &sm,
                &m2(
                    c,
                    &cplus[(j - 1) as usize],
                    &cplus[(ri as i64 + si - j - 1) as usize],
                ),
            );
        }
        if si != 1 {
            cplus[(si - 1) as usize] = div(
                c,
                &sub(c, &ser_get(&ser, ri as i64 + si)?, &sm),
                &m2(c, &two, &cplus[ri - 1]),
            );
        }
        si -= 1;
    }
    let mut cminus: Vec<Expr> = cplus.iter().map(|e| neg(c, e)).collect();
    let base = sub(c, &ser_get(&ser, ri as i64 + s)?, &sm);
    let rii = int(c, ri as i64);
    cplus[0] = div(
        c,
        &sub(c, &base, &m2(c, &rii, &cplus[ri - 1])),
        &m2(c, &two, &cplus[ri - 1]),
    );
    cminus[0] = div(
        c,
        &sub(c, &base, &m2(c, &rii, &cminus[ri - 1])),
        &m2(c, &two, &cminus[ri - 1]),
    );
    if cplus != cminus {
        return Ok(vec![cplus, cminus]);
    }
    Ok(vec![cplus])
}

/// `construct_d_case_4(ser, N)`.
pub fn construct_d_case_4(c: &Context, ser: &[(i64, Expr)], n: i64) -> Result<Vec<Vec<Expr>>> {
    let nn = n as usize;
    let mut dplus = vec![c.zero(); nn + 2];
    let two = int(c, 2);
    dplus[nn] = sqrt(c, &ser_get(ser, 2 * n)?);
    let mut sm = c.zero();
    let mut s = n - 1;
    let mut si = n - 1;
    while si > -2 {
        s = si;
        sm = c.zero();
        for j in (si + 1)..n {
            let k = (n + si - j) as usize;
            sm = a2(c, &sm, &m2(c, &dplus[j as usize], &dplus[k]));
        }
        if si != -1 {
            dplus[si as usize] = div(
                c,
                &sub(c, &ser_get(ser, n + si)?, &sm),
                &m2(c, &two, &dplus[nn]),
            );
        }
        si -= 1;
    }
    let mut dminus: Vec<Expr> = dplus.iter().map(|e| neg(c, e)).collect();
    let base = ser_get(ser, n + s)?;
    let ni = int(c, n);
    let last = nn + 1;
    dplus[last] = div(
        c,
        &sub(c, &sub(c, &base, &m2(c, &ni, &dplus[nn])), &sm),
        &m2(c, &two, &dplus[nn]),
    );
    dminus[last] = div(
        c,
        &sub(c, &sub(c, &base, &m2(c, &ni, &dminus[nn])), &sm),
        &m2(c, &two, &dminus[nn]),
    );
    if dplus != dminus {
        return Ok(vec![dplus, dminus]);
    }
    Ok(vec![dplus])
}

/// `construct_d_case_5(ser)`.
pub fn construct_d_case_5(c: &Context, ser: &[(i64, Expr)]) -> Result<Vec<Vec<Expr>>> {
    let d0 = sqrt(c, &ser_get(ser, 0)?);
    let d1 = div(c, &ser_get(ser, -1)?, &m2(c, &int(c, 2), &d0));
    let dplus = vec![d0, d1];
    let dminus: Vec<Expr> = dplus.iter().map(|e| neg(c, e)).collect();
    if dplus != dminus {
        return Ok(vec![dplus, dminus]);
    }
    Ok(vec![dplus])
}

/// `construct_d_case_6(num, den, x)`.
pub fn construct_d_case_6(c: &Context, num: &Poly, den: &Poly, x: &Expr) -> Result<Vec<Vec<Expr>>> {
    let x2 = pzz(c, &powi(c, x, 2), x)?;
    let s_inf = limit_at_inf(c, &c.poly_mul2(&x2, num)?, den, x)?;
    quarter_check(c, &s_inf)
}

/// `construct_d(num, den, x, val_inf)`.
fn construct_d(
    c: &Context,
    num: &Poly,
    den: &Poly,
    x: &Expr,
    val_inf: i64,
) -> Result<Vec<Vec<Expr>>> {
    let n = (-val_inf).div_euclid(2);
    let mul_ = if val_inf < 0 { -val_inf } else { 0 };
    let ser = rational_laurent_series(c, num, den, x, None, mul_, 1)?;
    if val_inf < 0 {
        construct_d_case_4(c, &ser, n)
    } else if val_inf == 0 {
        construct_d_case_5(c, &ser)
    } else {
        construct_d_case_6(c, num, den, x)
    }
}

/// `rational_laurent_series(num, den, x, r, m, n)` with `r = None` for
/// `oo`: `[(power, coefficient)]` from `m` down.
pub fn rational_laurent_series(
    c: &Context,
    num: &Poly,
    den: &Poly,
    x: &Expr,
    r: Option<&Expr>,
    m: i64,
    n: usize,
) -> Result<Vec<(i64, Expr)>> {
    let one = pext(c, &c.one(), x)?;
    let (mut num, mut den) = (num.clone(), den.clone());
    let mut r = r.cloned();
    if r.is_none() {
        let (a, b) = inverse_transform_poly(c, &num, &den, x)?;
        num = a;
        den = b;
        r = Some(c.zero());
    }
    let r = r.unwrap();
    if !r.is_zero() {
        let xr = pext(c, &a2(c, x, &r), x)?;
        num = transform(c, &num, &xr, &one)?;
        den = transform(c, &den, &xr, &one)?;
    }
    let (num, den) = cancel_include(c, &pmul_expr(c, &num, &powi(c, x, m))?, &den)?;
    let maxdegree = 1 + degree(c, &num)
        .unwrap_or(0)
        .max(degree(c, &den).unwrap_or(0)) as usize;
    let syms: Vec<Expr> = (0..maxdegree)
        .map(|i| c.dummy(Some(&format!("a{i}")), &[], None))
        .collect::<Result<_>>()?;
    // num - den*Poly(syms[::-1], x), as expressions
    let sp = add(
        c,
        syms.iter()
            .enumerate()
            .map(|(i, a)| m2(c, a, &powi(c, x, i as i64)))
            .collect(),
    );
    let diffe = expand(
        c,
        &sub(c, &c.poly_as_expr(&num), &m2(c, &c.poly_as_expr(&den), &sp)),
    )?;
    let dp = c.poly_new(&diffe, std::slice::from_ref(x), None)?;
    let mut all = c.poly_all_coeffs(&dp)?;
    all.reverse();
    all.truncate(maxdegree);
    let coeffs = c
        .linsolve_eqs(&all, &syms)?
        .ok_or_else(|| Error::InvalidArgument("not enough values to unpack".into()))?;
    let mut recursion = c.poly_all_coeffs(&den)?;
    recursion.reverse();
    let dv = recursion[0].clone();
    let rec_rhs = recursion[1..].to_vec();
    let mut series = coeffs;
    while series.len() < n {
        let len = series.len();
        let terms: Vec<Expr> = rec_rhs
            .iter()
            .enumerate()
            .map(|(k, cf)| m2(c, cf, &series[len - 1 - k]))
            .collect();
        let next = div(c, &add(c, terms), &dv);
        series.push(neg(c, &next));
    }
    Ok(series
        .into_iter()
        .enumerate()
        .map(|(i, v)| (m - i as i64, v))
        .collect())
}

/// `compute_m_ybar(x, poles, choice, N)`.
pub fn compute_m_ybar(
    c: &Context,
    x: &Expr,
    poles: &[Expr],
    choice: &[Vec<Expr>],
    n: i64,
) -> Result<(Expr, Expr)> {
    let bad_index = || Error::Index("list index out of range".into());
    let last = choice.last().ok_or_else(bad_index)?;
    let mut m = pext(c, last.last().ok_or_else(bad_index)?, x)?;
    let mut dybar = vec![];
    for (i, polei) in poles.iter().enumerate() {
        let coefficients = choice.get(i).ok_or_else(bad_index)?;
        for (j, cij) in coefficients.iter().enumerate() {
            dybar.push(div(c, cij, &powi(c, &sub(c, x, polei), j as i64 + 1)));
        }
        m = c.poly_sub(
            &m,
            &pext(c, coefficients.first().ok_or_else(bad_index)?, x)?,
        )?;
    }
    let mut ybar = add(c, dybar);
    for i in 0..=n.max(-1) {
        if i < 0 {
            break;
        }
        ybar = a2(
            c,
            &ybar,
            &m2(
                c,
                last.get(i as usize).ok_or_else(bad_index)?,
                &powi(c, x, i),
            ),
        );
    }
    Ok((c.poly_as_expr(&m), ybar))
}

/// `solve_aux_eq(numa, dena, numy, deny, x, m)`: `(psol, coeffs or the
/// equation, exists, is_general)`.
fn solve_aux_eq(
    c: &Context,
    numa: &Expr,
    dena: &Expr,
    numy: &Expr,
    deny: &Expr,
    x: &Expr,
    m: usize,
) -> Result<(Expr, Option<Pairs>, bool, bool)> {
    let psyms: Vec<Expr> = (0..m)
        .map(|i| c.dummy(Some(&format!("C{i}")), &[], None))
        .collect::<Result<_>>()?;
    // Poly(K.gens, x) + x**m: C0*x**(m-1) + ... + C_{m-1} + x**m
    // One sum (the same canonical Add as adding the terms one by one).
    let mut terms = vec![powi(c, x, m as i64)];
    for (i, s) in psyms.iter().enumerate() {
        terms.push(m2(c, s, &powi(c, x, (m - 1 - i) as i64)));
    }
    let psol = add(c, terms);
    let operator = AuxOperator::new(c, numa, dena, numy, deny, x)?;
    if m != 0 {
        let all = match operator.rational_coefficient_equations(c, x, &psyms)? {
            Some(all) => all,
            None => operator.symbolic_coefficient_equations(c, x, &psol, m)?,
        };
        let sol = c.linsolve_eqs(&all, &psyms)?;
        let d: Pairs = match sol {
            Some(v) => psyms.iter().cloned().zip(v).collect(),
            None => vec![],
        };
        let unknowns: std::collections::HashSet<_> = psyms.into_iter().collect();
        let is_general = d.iter().any(|(_, value)| {
            c.free_symbols(value)
                .iter()
                .any(|symbol| unknowns.contains(symbol))
        });
        Ok((psol, Some(d), true, is_general))
    } else {
        Ok((c.one(), None, expand(c, &operator.c0)?.is_zero(), false))
    }
}

/// The auxiliary equation's linear operator `p -> c2*p'' + c1*p' + c0*p`
/// (`solve_aux_eq`'s `auxeq` with the polynomial `p` left out).
struct AuxOperator {
    c0: Expr,
    c1: Expr,
    c2: Expr,
}

impl AuxOperator {
    fn new(
        c: &Context,
        numa: &Expr,
        dena: &Expr,
        numy: &Expr,
        deny: &Expr,
        x: &Expr,
    ) -> Result<Self> {
        let dnumy = diff(c, numy, x)?;
        let ddeny = diff(c, deny, x)?;
        let c0 = sub(
            c,
            &m2(
                c,
                dena,
                &add(
                    c,
                    vec![
                        m2(c, &dnumy, deny),
                        neg(c, &m2(c, numy, &ddeny)),
                        powi(c, numy, 2),
                    ],
                ),
            ),
            &m2(c, numa, &powi(c, deny, 2)),
        );
        let c1 = mul(c, vec![int(c, 2), numy.clone(), deny.clone(), dena.clone()]);
        let c2 = m2(c, &powi(c, deny, 2), dena);
        Ok(Self { c0, c1, c2 })
    }

    /// `Poly(expand(auxeq), x).all_coeffs()` for `p = psol` (degree `m`),
    /// by expanding the whole equation with the unknown coefficients in it.
    fn symbolic_coefficient_equations(
        &self,
        c: &Context,
        x: &Expr,
        psol: &Expr,
        m: usize,
    ) -> Result<Vec<Expr>> {
        let mut auxeq = m2(c, &self.c0, psol);
        if m >= 1 {
            let px = diff(c, psol, x)?;
            auxeq = a2(c, &auxeq, &m2(c, &px, &self.c1));
            if m >= 2 {
                auxeq = a2(c, &auxeq, &m2(c, &diff(c, &px, x)?, &self.c2));
            }
        }
        let auxeq = expand(c, &auxeq)?;
        let p = c.poly_new(&auxeq, std::slice::from_ref(x), None)?;
        c.poly_all_coeffs(&p)
    }

    /// The same equations as [`Self::symbolic_coefficient_equations`] for
    /// `p = x**m + psyms[0]*x**(m-1) + ... + psyms[m-1]`, when the
    /// operator's coefficients are polynomials in `x` over `ZZ` or `QQ`
    /// (else `None`).
    ///
    /// The operator is linear, so the coefficient of `x**j` in `L(p)` is
    /// `sum_k coeff(p, x**k) * coeff(L(x**k), x**j)`, and
    /// `L(x**k) = c0*x**k + k*c1*x**(k-1) + k*(k-1)*c2*x**(k-2)`. Each
    /// equation then has at most `deg + 3` terms, where expanding the
    /// symbolic product builds a polynomial over `QQ[C0, ..., C_{m-1}]`:
    /// quadratic in `m` (thousands of unknowns for large pole orders).
    fn rational_coefficient_equations(
        &self,
        c: &Context,
        x: &Expr,
        psyms: &[Expr],
    ) -> Result<Option<Vec<Expr>>> {
        let (Some(c0), Some(c1), Some(c2)) = (
            rational_coefficients(c, &self.c0, x)?,
            rational_coefficients(c, &self.c1, x)?,
            rational_coefficients(c, &self.c2, x)?,
        ) else {
            return Ok(None);
        };
        let m = psyms.len();
        // coeff(L(x**k), x**j)
        let entry = |j: usize, k: usize| -> BigRational {
            let (j, k) = (j as i64, k as i64);
            let mut value = BigRational::zero();
            if let Some(a) = at(&c0, j - k) {
                value += a;
            }
            if k >= 1 {
                if let Some(b) = at(&c1, j - k + 1) {
                    value += b * BigRational::from_integer(k.into());
                }
                if k >= 2 {
                    if let Some(a) = at(&c2, j - k + 2) {
                        value += a * BigRational::from_integer((k * (k - 1)).into());
                    }
                }
            }
            value
        };
        // x**k contributes to x**j for k in j-spread..=j+2.
        let spread = [c0.len(), c1.len() + 1, c2.len() + 2]
            .into_iter()
            .max()
            .unwrap_or(0);
        let top = m + spread;
        let mut forms: Vec<Vec<(usize, BigRational)>> = Vec::with_capacity(top + 1);
        for j in 0..=top {
            let low = j.saturating_sub(spread);
            let mut form = vec![];
            for k in low..=(j + 2).min(m) {
                let value = entry(j, k);
                if !value.is_zero() {
                    form.push((k, value));
                }
            }
            forms.push(form);
        }
        // `all_coeffs` starts at the leading (nonzero) coefficient; the
        // zero polynomial's is `[0]`.
        while forms.len() > 1 && forms.last().is_some_and(Vec::is_empty) {
            forms.pop();
        }
        let number = |r: BigRational| coef_to_expr(c, &Coef::Rat(r));
        Ok(Some(
            forms
                .into_iter()
                .rev()
                .map(|form| {
                    let terms = form
                        .into_iter()
                        .map(|(k, value)| {
                            if k == m {
                                number(value)
                            } else {
                                m2(c, &number(value), &psyms[m - 1 - k])
                            }
                        })
                        .collect();
                    add(c, terms)
                })
                .collect(),
        ))
    }
}

/// `v[i]`, or `None` out of range (negative included).
fn at(v: &[BigRational], i: i64) -> Option<&BigRational> {
    usize::try_from(i).ok().and_then(|i| v.get(i))
}

/// The coefficients of `e` as a polynomial in `x` over `ZZ` or `QQ`, lowest
/// degree first; `None` for any other polynomial or a non-polynomial.
fn rational_coefficients(c: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<BigRational>>> {
    let e = expand(c, e)?;
    let Ok(p) = c.poly_new(&e, std::slice::from_ref(x), None) else {
        return Ok(None);
    };
    if !matches!(p.dom, Dom::ZZ | Dom::QQ) {
        return Ok(None);
    }
    let all = c.poly_all_coeffs(&p)?;
    Ok(all
        .iter()
        .rev()
        .map(|v| v.as_number().and_then(|n| n.to_big_rational()))
        .collect())
}

/// `remove_redundant_sols(sol1, sol2, x)`: the one to drop, if any.
pub fn remove_redundant_sols(
    c: &Context,
    sol1: &Expr,
    sol2: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    let syms1 = atoms_where(sol1, is_symbol);
    let syms2 = atoms_where(sol2, is_symbol);
    let (n1, d1) = numer_denom(c, &together(c, sol1)?);
    let (n2, d2) = numer_denom(c, &together(c, sol2)?);
    let e = expand(c, &sub(c, &m2(c, &n1, &d2), &m2(c, &d1, &n2)))?;
    let mut syms = atoms_where(&e, is_symbol);
    syms.retain(|s| s != x);
    if syms.is_empty() {
        return Ok(e.is_zero().then(|| sol1.clone()));
    }
    let p = c.poly_new(&e, std::slice::from_ref(x), None)?;
    let all = c.poly_all_coeffs(&p)?;
    if c.linsolve_eqs(&all, &syms)?.is_some() {
        let s1: Vec<Expr> = syms1.iter().filter(|s| *s != x).cloned().collect();
        let s2: Vec<Expr> = syms2.iter().filter(|s| *s != x).cloned().collect();
        if syms1.len() > syms2.len() {
            return Ok(Some(sol2.clone()));
        } else if syms1.len() == syms2.len() {
            let co = |v: &[Expr]| v.iter().map(|e| c.count_ops(e)).sum::<i64>();
            return Ok(Some(if co(&s1) >= co(&s2) {
                sol1.clone()
            } else {
                sol2.clone()
            }));
        } else {
            return Ok(Some(sol1.clone()));
        }
    }
    Ok(None)
}

/// `get_gen_sol_from_part_sol(part_sols, a, x)`.
fn gen_sol_from_part_sol(c: &Context, part: &[Expr], _a: &Expr, x: &Expr) -> Result<Option<Expr>> {
    match part.len() {
        0 => Ok(None),
        1 => {
            let y1 = &part[0];
            let i = exp(c, &integral(c, &m2(c, &int(c, 2), y1), x)?)?;
            // y = y1 + 1/z requires z' = 2*y1*z + 1, not +a.
            let primitive = integral(c, &powi(c, &i, -1), x)?;
            let z = m2(c, &i, &a2(c, &primitive, &dummy(c, "C1")));
            let z = doit(c, &z)?;
            if z.is_zero() {
                return Ok(Some(y1.clone()));
            }
            Ok(Some(a2(c, y1, &powi(c, &z, -1))))
        }
        2 => {
            let (y1, y2) = (&part[0], &part[1]);
            let c1 = dummy(c, "C1");
            let u = m2(
                c,
                &c1,
                &doit(c, &exp(c, &integral(c, &sub(c, y2, y1), x)?)?)?,
            );
            if u.is_one() {
                return Ok(Some(y2.clone()));
            }
            Ok(Some(div(
                c,
                &sub(c, &m2(c, y2, &u), y1),
                &sub(c, &u, &c.one()),
            )))
        }
        _ => {
            let (y1, y2, y3) = (&part[0], &part[1], &part[2]);
            let c1 = dummy(c, "C1");
            let cp1 = a2(c, &c1, &c.one());
            Ok(Some(div(
                c,
                &mul(c, vec![cp1.clone(), y2.clone(), sub(c, y1, y3)]),
                &add(
                    c,
                    vec![m2(c, &c1, y1), y2.clone(), neg(c, &m2(c, &cp1, y3))],
                ),
            )))
        }
    }
}

/// SymPy's public particular-to-general helper. The solver's internal
/// variant above intentionally uses a corrected single-solution formula.
pub fn get_gen_sol_from_part_sol(
    c: &Context,
    part: &[Expr],
    a: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    match part.len() {
        0 => Ok(None),
        1 => {
            let y1 = &part[0];
            let i = exp(c, &integral(c, &m2(c, &int(c, 2), y1), x)?)?;
            let z = doit(c, &m2(c, &i, &integral(c, &div(c, a, &i), x)?))?;
            if a.is_zero() || z.is_zero() {
                Ok(Some(y1.clone()))
            } else {
                Ok(Some(a2(c, y1, &powi(c, &z, -1))))
            }
        }
        2 => {
            let (y1, y2) = (&part[0], &part[1]);
            let mut u = doit(c, &exp(c, &integral(c, &sub(c, y2, y1), x)?)?)?;
            let is_dummy =
                |e: &Expr| matches!(e.node(), crate::Node::Symbol(s) if s.dummy_index().is_some());
            if atoms_where(y1, is_dummy).is_empty() && atoms_where(y2, is_dummy).is_empty() {
                u = m2(c, &dummy(c, "C1"), &u);
            }
            if u.is_one() {
                Ok(Some(y2.clone()))
            } else {
                Ok(Some(div(
                    c,
                    &sub(c, &m2(c, y2, &u), y1),
                    &sub(c, &u, &c.one()),
                )))
            }
        }
        _ => gen_sol_from_part_sol(c, part, a, x),
    }
}

/// `solve_riccati(fx, x, b0, b1, b2, gensol)`.
pub fn solve_riccati(
    c: &Context,
    fx: &Expr,
    x: &Expr,
    b0: &Expr,
    b1: &Expr,
    b2: &Expr,
    gensol: bool,
) -> Result<Vec<Expr>> {
    let a = normal_a(c, x, b0, b1, b2)?;
    let a_t = together(c, &a)?;
    let (n0, d0) = numer_denom(c, &a_t);
    let (num, den) = cancel_include(c, &pext(c, &n0, x)?, &pext(c, &d0, x)?)?;
    let mut presol: Vec<(Expr, bool)> = vec![];
    let num_e = c.poly_as_expr(&num);
    let den_e = c.poly_as_expr(&den);
    if num_e.is_zero() {
        presol.push((powi(c, &a2(c, x, &dummy(c, "C1")), -1), true));
    } else if !has_free(c, &num_e, x) && !has_free(c, &den_e, x) {
        presol.push((sqrt(c, &a), false));
        presol.push((neg(c, &sqrt(c, &a)), false));
    }
    let raw = c.roots_poly(&den, RootsOpts::default(), true)?;
    let poles_m = c.roots_merge(raw);
    let poles: Vec<Expr> = poles_m.iter().map(|(p, _)| p.clone()).collect();
    let muls: Vec<i64> = poles_m.iter().map(|(_, m)| *m as i64).collect();
    let val_inf = val_at_inf(c, &num, &den).unwrap_or(i64::MAX);
    // Without poles, a solution can still be a polynomial.
    let polynomial = !has_free(c, &den_e, x) && val_inf < 0 && val_inf % 2 == 0;
    if !poles.is_empty() || polynomial {
        if !check_necessary_conds(val_inf, &muls) {
            return value_err("Rational Solution doesn't exist");
        }
        let mut cs: Vec<Vec<Vec<Expr>>> = vec![];
        for (pole, m) in poles.iter().zip(&muls) {
            cs.push(match m {
                1 => vec![vec![c.one()]],
                2 => construct_c_case_1(c, &num, &den, x, pole)?,
                _ => construct_c_case_2(c, &num, &den, x, pole, *m)?,
            });
        }
        cs.push(construct_d(c, &num, &den, x, val_inf)?);
        // itertools.product(*c)
        let mut choices: Vec<Vec<Vec<Expr>>> = vec![vec![]];
        for opts in &cs {
            let mut next = vec![];
            for ch in &choices {
                for o in opts {
                    let mut ch2 = ch.clone();
                    ch2.push(o.clone());
                    next.push(ch2);
                }
            }
            choices = next;
        }
        for choice in choices {
            let (m, ybar) = compute_m_ybar(c, x, &poles, &choice, (-val_inf).div_euclid(2))?;
            let (ny, dy) = numer_denom(c, &together(c, &ybar)?);
            let numy = c.poly_as_expr(&pext(c, &ny, x)?);
            let deny = c.poly_as_expr(&pext(c, &dy, x)?);
            let f = crate::assume::facts(&m);
            if f.nonnegative() == Some(true) && f.integer() == Some(true) {
                let mi = m.as_number().and_then(num_to_i64).unwrap_or(0) as usize;
                let (psol, coeffs, exists, is_general) =
                    solve_aux_eq(c, &num_e, &den_e, &numy, &deny, x, mi)?;
                if exists {
                    match coeffs {
                        None => presol.push((ybar, false)),
                        Some(d) if !d.is_empty() => {
                            let psol = xreplace(&psol, &d)?;
                            let solution = a2(c, &ybar, &div(c, &diff(c, &psol, x)?, &psol));
                            presol.push((solution, is_general));
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }
    let mut remove: Vec<Expr> = vec![];
    for i in 0..presol.len() {
        for j in (i + 1)..presol.len() {
            if let Some(r) = remove_redundant_sols(c, &presol[i].0, &presol[j].0, x)? {
                if !remove.contains(&r) {
                    remove.push(r);
                }
            }
        }
    }
    let candidates: Vec<_> = presol
        .into_iter()
        .filter(|(solution, _)| !remove.contains(solution))
        .collect();
    let general = candidates
        .iter()
        .find(|(_, is_general)| *is_general)
        .map(|(solution, _)| solution.clone());
    let mut sols: Vec<Expr> = candidates
        .into_iter()
        .map(|(solution, _)| solution)
        .collect();
    let bp = default_bp(c, x, b1, b2)?;
    if gensol {
        sols = match general {
            Some(solution) => vec![solution],
            None => gen_sol_from_part_sol(c, &sols, &a, x)?
                .into_iter()
                .collect(),
        };
    }
    let mut out = vec![];
    for y in sols {
        let inv = riccati_inverse_normal(c, &y, x, b1, b2, Some(&bp))?;
        let opts = PolyOpts {
            extension: true,
            ..PolyOpts::default()
        };
        out.push(eq(c, fx, &c.cancel_opts(&inv, &opts)?)?);
    }
    Ok(out)
}

/// `RationalRiccati._matches`.
pub fn rational_riccati_match(p: &OdeProblem) -> Result<Option<Matched>> {
    if p.order() != 1 {
        return Ok(None);
    }
    let eq = p.eq_expanded()?;
    let f = head(&p.func).unwrap();
    Ok(match_riccati(&p.c, &eq, &f, &p.sym)?.map(|b| Matched::Wilds(b.to_vec())))
}

/// `RationalRiccati._get_general_solution`.
pub fn rational_riccati_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let Matched::Wilds(b) = m else { unreachable!() };
    let c = &p.c;
    let rational = solve_riccati(c, &p.func, &p.sym, &b[0], &b[1], &b[2], true);
    if let Ok(solutions) = &rational
        && !solutions.is_empty()
    {
        return rational;
    }
    match linearization::solve(c, &p.eq_preprocessed()?, &p.func, &[])? {
        Some(solution) => Ok(vec![solution]),
        None => not_impl(format!(
            "the Riccati equation {} has no rational solution, and its linear equation is not solved",
            sstr(&p.eq)
        )),
    }
}

#[cfg(test)]
mod tests;

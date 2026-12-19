//! The Smith and Hermite normal forms
//! (`sympy/polys/matrices/normalforms.py`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};

use super::dense::Rows;
use super::{DMError, DMResult, DMat, Rep};
use crate::domain::{Coef, Dom};

/// `add_columns(m, i, j, a, b, c, d)`: columns `i, j` replaced by
/// `a*i + b*j` and `c*i + d*j` (the second with the updated `i` when
/// `i == j`, as SymPy assigns in place).
#[allow(clippy::too_many_arguments)]
fn add_columns(
    m: &mut Rows,
    i: usize,
    j: usize,
    a: &Coef,
    b: &Coef,
    c: &Coef,
    d: &Coef,
    k: &Dom,
    modulus: Option<&BigInt>,
) {
    for row in m.iter_mut() {
        let e = row[i].clone();
        row[i] = residue(k.add(&k.mul(a, &e), &k.mul(b, &row[j])), modulus);
        row[j] = residue(k.add(&k.mul(c, &e), &k.mul(d, &row[j])), modulus);
    }
}

#[allow(clippy::needless_range_loop, clippy::too_many_arguments)]
fn add_rows(
    m: &mut Rows,
    i: usize,
    j: usize,
    a: &Coef,
    b: &Coef,
    c: &Coef,
    d: &Coef,
    k: &Dom,
    modulus: Option<&BigInt>,
) {
    let n = m[0].len();
    for kk in 0..n {
        let e = m[i][kk].clone();
        m[i][kk] = residue(k.add(&k.mul(a, &e), &k.mul(b, &m[j][kk])), modulus);
        m[j][kk] = residue(k.add(&k.mul(c, &e), &k.mul(d, &m[j][kk])), modulus);
    }
}

fn residue(value: Coef, modulus: Option<&BigInt>) -> Coef {
    match modulus {
        Some(d) => Coef::Int(value.as_int().mod_floor(d)),
        None => value,
    }
}

fn eye(n: usize, k: &Dom) -> Rows {
    (0..n)
        .map(|j| {
            (0..n)
                .map(|i| if i == j { k.one() } else { k.zero() })
                .collect()
        })
        .collect()
}

fn matmul(a: &Rows, b: &Rows, k: &Dom) -> Rows {
    let n = b.first().map_or(0, Vec::len);
    let mut c = vec![vec![k.zero(); n]; a.len()];
    super::dense::imatmul(&mut c, a, b, k);
    c
}

type Snf = (Vec<Coef>, Option<(Rows, Rows)>);

/// `_smith_normal_decomp(m, domain, shape, full)`: the invariant factors
/// and, when `full`, the transformations `s` and `t`.
pub fn smith_normal_decomp(
    m: &mut Rows,
    k: &Dom,
    rows: usize,
    cols: usize,
    full: bool,
) -> DMResult<Snf> {
    // A certified modulus bounds Smith elimination. Only select it when
    // no transformation matrices are requested: those
    // noncanonical matrices must remain byte-for-byte the source algorithm's.
    if !full && *k == Dom::ZZ && rows >= 32 && cols >= rows {
        let a = Rep::Dense(DMat::new(m.clone(), rows, cols, k.clone()));
        if let Some(d) = certified_modulus(&a)? {
            // The exponent of coker(A) divides every maximal minor D.
            // Work over Z/DZ, bounding every row/column update, then recover
            // its integer invariant factors as gcd(diagonal_entry, D).
            let mut reduced: Rows = m
                .iter()
                .map(|r| r.iter().cloned().map(|v| residue(v, Some(&d))).collect())
                .collect();
            let (invs, _) =
                smith_normal_decomp_inner(&mut reduced, k, rows, cols, false, Some(&d))?;
            return Ok((
                invs.into_iter()
                    .map(|v| Coef::Int(v.as_int().gcd(&d)))
                    .collect(),
                None,
            ));
        }
    }
    smith_normal_decomp_classical(m, k, rows, cols, full)
}

fn smith_normal_decomp_classical(
    m: &mut Rows,
    k: &Dom,
    rows: usize,
    cols: usize,
    full: bool,
) -> DMResult<Snf> {
    smith_normal_decomp_inner(m, k, rows, cols, full, None)
}

#[allow(clippy::needless_late_init)]
fn smith_normal_decomp_inner(
    m: &mut Rows,
    k: &Dom,
    rows: usize,
    cols: usize,
    full: bool,
    modulus: Option<&BigInt>,
) -> DMResult<Snf> {
    let pid = match k {
        Dom::RR(_) => false,
        Dom::Poly(r) => r.dom.is_field() && r.dom.is_exact() && r.symbols.len() == 1,
        _ => true,
    };
    if !pid {
        return Err(DMError::PyValue(format!(
            "The matrix entries must be over a principal ideal domain, but got {}",
            k.name()
        )));
    }
    let (zero, one) = (k.zero(), k.one());
    if rows == 0 || cols == 0 {
        return Ok((vec![], full.then(|| (eye(rows, k), eye(cols, k)))));
    }
    let mut s = eye(rows, k);
    let mut t = eye(cols, k);
    let neg = |x: &Coef| k.neg(x);
    let clear_column = |m: &mut Rows, s: &mut Rows| -> DMResult<()> {
        let mut pivot = m[0][0].clone();
        for j in 1..rows {
            if m[j][0].is_zero() {
                continue;
            }
            let (d, r) = k.div(&m[j][0], &pivot)?;
            if r.is_zero() {
                add_rows(m, 0, j, &one, &zero, &neg(&d), &one, k, modulus);
                if full {
                    add_rows(s, 0, j, &one, &zero, &neg(&d), &one, k, modulus);
                }
            } else {
                let (a, b, g) = k.gcdex(&pivot, &m[j][0])?;
                let d0 = k.exquo(&m[j][0], &g)?;
                let dj = k.exquo(&pivot, &g)?;
                add_rows(m, 0, j, &a, &b, &d0, &neg(&dj), k, modulus);
                if full {
                    add_rows(s, 0, j, &a, &b, &d0, &neg(&dj), k, modulus);
                }
                pivot = g;
            }
        }
        Ok(())
    };
    let clear_row = |m: &mut Rows, t: &mut Rows| -> DMResult<()> {
        let mut pivot = m[0][0].clone();
        for j in 1..cols {
            if m[0][j].is_zero() {
                continue;
            }
            let (d, r) = k.div(&m[0][j], &pivot)?;
            if r.is_zero() {
                add_columns(m, 0, j, &one, &zero, &neg(&d), &one, k, modulus);
                if full {
                    add_columns(t, 0, j, &one, &zero, &neg(&d), &one, k, modulus);
                }
            } else {
                let (a, b, g) = k.gcdex(&pivot, &m[0][j])?;
                let d0 = k.exquo(&m[0][j], &g)?;
                let dj = k.exquo(&pivot, &g)?;
                add_columns(m, 0, j, &a, &b, &d0, &neg(&dj), k, modulus);
                if full {
                    add_columns(t, 0, j, &a, &b, &d0, &neg(&dj), k, modulus);
                }
                pivot = g;
            }
        }
        Ok(())
    };
    let ind: Vec<usize> = (0..rows).filter(|&i| !m[i][0].is_zero()).collect();
    if ind.first().is_some_and(|&i| i != 0) {
        m.swap(0, ind[0]);
        if full {
            s.swap(0, ind[0]);
        }
    } else {
        let ind: Vec<usize> = (0..cols).filter(|&j| !m[0][j].is_zero()).collect();
        if let Some(&j0) = ind.first().filter(|&&j| j != 0) {
            for row in m.iter_mut() {
                row.swap(0, j0);
            }
            if full {
                for row in t.iter_mut() {
                    row.swap(0, j0);
                }
            }
        }
    }
    while (1..cols).any(|i| !m[0][i].is_zero()) || (1..rows).any(|i| !m[i][0].is_zero()) {
        clear_column(m, &mut s)?;
        clear_row(m, &mut t)?;
    }
    if !m[0][0].is_zero() {
        let mut c = k.canonical_unit(&m[0][0]);
        if k.is_field() {
            c = k.exquo(&one, &m[0][0])?;
        }
        if !k.is_one(&c) {
            m[0][0] = k.mul(&m[0][0], &c);
            if full {
                s[0] = s[0].iter().map(|e| k.mul(e, &c)).collect();
            }
        }
    }
    let invs: Vec<Coef>;
    if rows == 1 || cols == 1 {
        invs = vec![];
    } else {
        let mut lower: Rows = m[1..].iter().map(|r| r[1..].to_vec()).collect();
        let (inv, st) =
            smith_normal_decomp_inner(&mut lower, k, rows - 1, cols - 1, full, modulus)?;
        if let Some((s_small, t_small)) = st {
            let mut s2: Rows = vec![
                std::iter::once(one.clone())
                    .chain((1..rows).map(|_| zero.clone()))
                    .collect(),
            ];
            s2.extend(
                s_small
                    .into_iter()
                    .map(|r| std::iter::once(zero.clone()).chain(r).collect()),
            );
            let mut t2: Rows = vec![
                std::iter::once(one.clone())
                    .chain((1..cols).map(|_| zero.clone()))
                    .collect(),
            ];
            t2.extend(
                t_small
                    .into_iter()
                    .map(|r| std::iter::once(zero.clone()).chain(r).collect()),
            );
            s = matmul(&s2, &s, k);
            t = matmul(&t, &t2, k);
        }
        invs = inv;
    }
    let result: Vec<Coef>;
    if !m[0][0].is_zero() {
        let mut res = vec![m[0][0].clone()];
        res.extend(invs);
        for i in 0..res.len() - 1 {
            let (a, b) = (res[i].clone(), res[i + 1].clone());
            if !b.is_zero() && !k.div(&b, &a)?.1.is_zero() {
                let (x, y, d) = if full {
                    k.gcdex(&a, &b)?
                } else {
                    (zero.clone(), zero.clone(), k.try_gcd(&a, &b)?)
                };
                let alpha = k.div(&a, &d)?.0;
                if full {
                    let beta = k.div(&b, &d)?.0;
                    add_rows(&mut s, i, i + 1, &one, &zero, &x, &one, k, modulus);
                    add_columns(&mut t, i, i + 1, &one, &y, &zero, &one, k, modulus);
                    add_rows(
                        &mut s,
                        i,
                        i + 1,
                        &one,
                        &neg(&alpha),
                        &zero,
                        &one,
                        k,
                        modulus,
                    );
                    add_columns(&mut t, i, i + 1, &one, &zero, &neg(&beta), &one, k, modulus);
                    add_rows(&mut s, i, i + 1, &zero, &one, &neg(&one), &zero, k, modulus);
                }
                res[i + 1] = k.mul(&b, &alpha);
                res[i] = d;
            } else {
                break;
            }
        }
        result = res;
    } else {
        if full {
            if rows > 1 {
                s.rotate_left(1);
            }
            if cols > 1 {
                for row in t.iter_mut() {
                    row.rotate_left(1);
                }
            }
        }
        let mut res = invs;
        res.push(m[0][0].clone());
        result = res;
    }
    Ok((result, full.then_some((s, t))))
}

/// `_gcdex(a, b)` of `normalforms`: as `ZZ.gcdex`, but `(±1, 0, |a|)`
/// when `a` divides `b`.
fn gcdex(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let (mut x, mut y, g) = crate::domain::int_gcdex(a, b);
    if !a.is_zero() && b.mod_floor(a).is_zero() {
        y = BigInt::zero();
        x = if a.is_negative() {
            BigInt::from(-1)
        } else {
            BigInt::from(1)
        };
    }
    (x, y, g)
}

fn ints(m: &DMat) -> Vec<Vec<BigInt>> {
    m.a.iter()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Coef::Int(n) => n.clone(),
                    _ => panic!("an integer"),
                })
                .collect()
        })
        .collect()
}

fn add_columns_zz(
    m: &mut [Vec<BigInt>],
    i: usize,
    j: usize,
    a: &BigInt,
    b: &BigInt,
    c: &BigInt,
    d: &BigInt,
) {
    for row in m.iter_mut() {
        let e = row[i].clone();
        row[i] = a * &e + b * &row[j];
        row[j] = c * &e + d * &row[j];
    }
}

fn to_dmat(m: Vec<Vec<BigInt>>, rows: usize, cols: usize) -> DMat {
    DMat::new(
        m.into_iter()
            .map(|r| r.into_iter().map(Coef::Int).collect())
            .collect(),
        rows,
        cols,
        Dom::ZZ,
    )
}

/// `_hermite_normal_form(A)`.
pub fn hermite_normal_form(a: &Rep) -> DMResult<DMat> {
    if *a.dom() != Dom::ZZ {
        return Err(DMError::Domain("Matrix must be over domain ZZ.".into()));
    }
    if let Some(h) = certified_modular_hnf(a)? {
        return Ok(h);
    }
    hermite_normal_form_classical(a)
}

/// A cheap certificate, not an assumption about full row rank.
fn certified_modular_hnf(a: &Rep) -> DMResult<Option<DMat>> {
    match certified_modulus(a)? {
        Some(d) => hermite_normal_form_modulo_d(a, &d).map(Some),
        None => Ok(None),
    }
}

fn certified_modulus(a: &Rep) -> DMResult<Option<BigInt>> {
    let (m, n) = a.shape();
    // A nonzero maximal minor certifies full row rank. Its determinant is
    // a multiple of the column-lattice determinant, hence a valid modulus
    // for the canonical modular HNF. Small inputs retain the classical path.
    // A singular selected minor is inconclusive, so fall back rather than
    // assuming rank deficiency or changing rectangular/rank-deficient output.
    if m >= 32 && n >= m {
        let rows: Vec<_> = (0..m).collect();
        let cols: Vec<_> = (n - m..n).collect();
        let minor = a.to_dense().extract(&rows, &cols);
        if let Coef::Int(det) = minor.det()? {
            if !det.is_zero() {
                return Ok(Some(det.abs()));
            }
        }
    }
    Ok(None)
}

fn hermite_normal_form_classical(a: &Rep) -> DMResult<DMat> {
    let (m, n) = a.shape();
    let mut am = ints(&a.to_dense());
    let mut k = n;
    for i in (0..m).rev() {
        if k == 0 {
            break;
        }
        k -= 1;
        for j in (0..k).rev() {
            if !am[i][j].is_zero() {
                let (u, v, d) = gcdex(&am[i][k], &am[i][j]);
                let (r, s) = (am[i][k].div_floor(&d), am[i][j].div_floor(&d));
                add_columns_zz(&mut am, k, j, &u, &v, &-s, &r);
            }
        }
        let mut b = am[i][k].clone();
        if b.is_negative() {
            let (m1, z) = (BigInt::from(-1), BigInt::zero());
            add_columns_zz(&mut am, k, k, &m1, &z, &m1, &z);
            b = -b;
        }
        if b.is_zero() {
            k += 1;
        } else {
            for j in k + 1..n {
                let q = am[i][j].div_floor(&b);
                let (one, z) = (BigInt::from(1), BigInt::zero());
                add_columns_zz(&mut am, j, k, &one, &-q, &z, &one);
            }
        }
    }
    let full = to_dmat(am, m, n);
    let cols: Vec<usize> = (k..n).collect();
    Ok(full.extract(&(0..m).collect::<Vec<_>>(), &cols))
}

fn symmetric_residue(a: BigInt, m: &BigInt) -> BigInt {
    if a > m.div_floor(&BigInt::from(2)) {
        a - m
    } else {
        a
    }
}

/// `_hermite_normal_form_modulo_D(A, D)`.
pub fn hermite_normal_form_modulo_d(a: &Rep, dd: &BigInt) -> DMResult<DMat> {
    if *a.dom() != Dom::ZZ {
        return Err(DMError::Domain("Matrix must be over domain ZZ.".into()));
    }
    if *dd < BigInt::from(1) {
        return Err(DMError::Domain(
            "Modulus D must be positive element of domain ZZ.".into(),
        ));
    }
    let (m, n) = a.shape();
    if n < m {
        return Err(DMError::Shape(
            "Matrix must have at least as many columns as rows.".into(),
        ));
    }
    let mut am = ints(&a.to_dense());
    let mut w: Vec<Vec<Option<BigInt>>> = vec![vec![None; m]; m];
    let mut k = n;
    let mut r = dd.clone();
    let add_mod = |am: &mut [Vec<BigInt>],
                   rr: &BigInt,
                   i: usize,
                   j: usize,
                   a: &BigInt,
                   b: &BigInt,
                   c: &BigInt,
                   d: &BigInt| {
        for row in am.iter_mut() {
            let e = row[i].clone();
            row[i] = symmetric_residue((a * &e + b * &row[j]).mod_floor(rr), rr);
            row[j] = symmetric_residue((c * &e + d * &row[j]).mod_floor(rr), rr);
        }
    };
    for i in (0..m).rev() {
        k -= 1;
        for j in (0..k).rev() {
            if !am[i][j].is_zero() {
                let (u, v, d) = gcdex(&am[i][k], &am[i][j]);
                let (rr, s) = (am[i][k].div_floor(&d), am[i][j].div_floor(&d));
                add_mod(&mut am, &r, k, j, &u, &v, &-s, &rr);
            }
        }
        let mut b = am[i][k].clone();
        if b.is_zero() {
            am[i][k] = r.clone();
            b = r.clone();
        }
        let (u, _, d) = gcdex(&b, &r);
        for ii in 0..m {
            w[ii][i] = Some((&u * &am[ii][k]).mod_floor(&r));
        }
        if w[i][i].as_ref().is_some_and(|x| x.is_zero()) {
            w[i][i] = Some(r.clone());
        }
        for j in i + 1..m {
            let wij = w[i][j].clone().expect("set");
            let wii = w[i][i].clone().expect("set");
            let q = wij.div_floor(&wii);
            for row in w.iter_mut() {
                let e = row[j].clone().expect("set");
                let f = row[i].clone().expect("set");
                row[j] = Some(&e + -&q * &f);
                row[i] = Some(f);
            }
        }
        r = r.div_floor(&d);
    }
    let rows: Vec<Vec<BigInt>> = w
        .into_iter()
        .map(|r| r.into_iter().map(|x| x.unwrap_or_default()).collect())
        .collect();
    Ok(to_dmat(rows, m, m))
}

#[cfg(test)]
#[path = "normalforms/tests.rs"]
mod tests;

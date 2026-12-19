//! The in-place algorithms of `sympy/polys/matrices/dense.py` (`ddm_irref`,
//! `ddm_idet`, ...) on lists of rows.

use num_rational::BigRational;

use super::{DMError, DMResult};
use crate::domain::{Coef, Dom};

pub type Rows = Vec<Vec<Coef>>;

/// `ddm_transpose`.
pub fn transpose(a: &[Vec<Coef>], cols: usize) -> Rows {
    (0..cols)
        .map(|j| a.iter().map(|r| r[j].clone()).collect())
        .collect()
}

/// `ddm_iadd`, `ddm_isub`.
pub fn iadd(a: &mut Rows, b: &[Vec<Coef>], k: &Dom, sub: bool) {
    for (ai, bi) in a.iter_mut().zip(b) {
        for (aij, bij) in ai.iter_mut().zip(bi) {
            *aij = if sub {
                k.sub(aij, bij)
            } else {
                k.add(aij, bij)
            };
        }
    }
}

/// `ddm_ineg`.
pub fn ineg(a: &mut Rows, k: &Dom) {
    for ai in a.iter_mut() {
        for aij in ai.iter_mut() {
            *aij = k.neg(aij);
        }
    }
}

/// `ddm_imul` (`a[i][j] * b`) or `ddm_irmul` (`b * a[i][j]`).
pub fn imul(a: &mut Rows, b: &Coef, k: &Dom, right: bool) {
    for ai in a.iter_mut() {
        for aij in ai.iter_mut() {
            *aij = if right { k.mul(b, aij) } else { k.mul(aij, b) };
        }
    }
}

/// `ddm_imatmul(a, b, c)`: `a += b * c`.
pub fn imatmul(a: &mut Rows, b: &[Vec<Coef>], c: &[Vec<Coef>], k: &Dom) {
    let ncols = c.first().map_or(0, Vec::len);
    if matches!(k, Dom::ZZ | Dom::QQ) {
        // Borrow coefficients rather than cloning the whole right matrix.
        let ct: Vec<Vec<&Coef>> = (0..ncols)
            .map(|j| c.iter().map(|row| &row[j]).collect())
            .collect();
        // Sparse right columns can be cheaper to walk than left rows.
        // Do not allocate nonzero indices for densely populated columns.
        let sparse_columns: Vec<Option<Vec<(usize, &Coef)>>> = ct
            .iter()
            .map(|col| {
                let count = col.iter().filter(|y| !y.is_zero()).count();
                (count < col.len() / 2).then(|| {
                    col.iter()
                        .enumerate()
                        .filter(|(_, y)| !y.is_zero())
                        .map(|(i, y)| (i, *y))
                        .collect()
                })
            })
            .collect();
        // The dense representation does not imply dense data. Reuse row
        // or column structural nonzeros, retaining the original dot-product
        // order. Only exact integer/rational coefficients take this path:
        // 0*Inf is not zero in float fields,
        // and EX arithmetic can expose the order of simplifications.
        for (bi, ai) in b.iter().zip(a.iter_mut()) {
            let nonzero: Vec<_> = bi
                .iter()
                .enumerate()
                .filter(|(_, x)| !x.is_zero())
                .collect();
            for (j, ctj) in ct.iter().enumerate() {
                let mut s = ai[j].clone();
                if let Some(column) = sparse_columns[j]
                    .as_ref()
                    .filter(|col| col.len() < nonzero.len())
                {
                    for &(i, y) in column {
                        if let Some(x) = bi.get(i).filter(|x| !x.is_zero()) {
                            s = k.add(&s, &k.mul(x, y));
                        }
                    }
                } else {
                    for &(i, x) in &nonzero {
                        if let Some(y) = ctj.get(i).filter(|y| !y.is_zero()) {
                            s = k.add(&s, &k.mul(x, y));
                        }
                    }
                }
                ai[j] = s;
            }
        }
        return;
    }
    let ct = transpose(c, ncols);
    for (bi, ai) in b.iter().zip(a.iter_mut()) {
        for (j, ctj) in ct.iter().enumerate() {
            let mut s = ai[j].clone();
            for (x, y) in bi.iter().zip(ctj) {
                s = k.add(&s, &k.mul(x, y));
            }
            ai[j] = s;
        }
    }
}

/// `abs(x)` for the partial pivoting of real and complex floats: a value
/// to compare, as an exact rational (the squared modulus for `CC`).
fn magnitude(x: &Coef) -> DMResult<BigRational> {
    let q = |m: &bela_mp::mpf::Mpf| -> DMResult<BigRational> {
        let (p, q) = crate::floats::to_rational(m, &1.into(), false)?;
        Ok(BigRational::new(p, q))
    };
    Ok(match x {
        Coef::Real(r, _) => {
            let v = q(r)?;
            if v < BigRational::default() { -v } else { v }
        }
        Coef::Cplx(z, _) => {
            let (a, b) = (q(&z.0)?, q(&z.1)?);
            &a * &a + &b * &b
        }
        _ => BigRational::default(),
    })
}

/// `x ** -1` in a field: `ExtElem.__pow__` inverts a finite extension's
/// element, the other fields divide one by it.
pub fn inverse(k: &Dom, x: &Coef) -> DMResult<Coef> {
    Ok(match x {
        Coef::FinExt(a) => k.fe().inverse(a)?,
        _ => k.exquo(&k.one(), x)?,
    })
}

/// `ddm_irref(a, _partial_pivot)`: the reduced row echelon form in place
/// (over a field), and the pivot columns.
#[allow(clippy::needless_range_loop)]
pub fn irref(a: &mut Rows, k: &Dom, partial_pivot: bool) -> DMResult<Vec<usize>> {
    let m = a.len();
    if m == 0 {
        return Ok(vec![]);
    }
    let n = a[0].len();
    let mut i = 0;
    let mut pivots = vec![];
    for j in 0..n {
        if partial_pivot {
            let mut ip = i;
            let mut best = magnitude(&a[i][j])?;
            for r in i + 1..m {
                let v = magnitude(&a[r][j])?;
                if v > best {
                    best = v;
                    ip = r;
                }
            }
            a.swap(i, ip);
        }
        if a[i][j].is_zero() {
            match (i + 1..m).find(|&ip| !a[ip][j].is_zero()) {
                Some(ip) => a.swap(i, ip),
                None => continue,
            }
        }
        let aij = a[i][j].clone();
        let inv = inverse(k, &aij)?;
        for l in j..n {
            a[i][l] = k.mul(&a[i][l], &inv);
        }
        let ai = a[i].clone();
        for (r, ak) in a.iter_mut().enumerate() {
            if r == i || ak[j].is_zero() {
                continue;
            }
            let akj = ak[j].clone();
            ak[j] = k.sub(&ak[j], &akj);
            for l in j + 1..n {
                ak[l] = k.sub(&ak[l], &k.mul(&akj, &ai[l]));
            }
        }
        pivots.push(j);
        i += 1;
        if i >= m {
            break;
        }
    }
    Ok(pivots)
}

fn exquo(k: &Dom, a: &Coef, d: &Option<Coef>) -> DMResult<Coef> {
    match d {
        Some(d) => Ok(k.exquo(a, d)?),
        None => Ok(a.clone()),
    }
}

/// `ddm_irref_den(a, K)`: the fraction-free reduced row echelon form in
/// place, its denominator and the pivot columns.
pub fn irref_den(a: &mut Rows, k: &Dom) -> DMResult<(Coef, Vec<usize>)> {
    let m = a.len();
    if m == 0 {
        return Ok((k.one(), vec![]));
    }
    let n = a[0].len();
    let mut d: Option<Coef> = None;
    let mut pivots: Vec<usize> = vec![];
    let mut no_pivots: Vec<usize> = vec![];
    let mut i = 0;
    for j in 0..n {
        if a[i][j].is_zero() {
            match (i + 1..m).find(|&ip| !a[ip][j].is_zero()) {
                Some(ip) => a.swap(i, ip),
                None => {
                    no_pivots.push(j);
                    continue;
                }
            }
        }
        let aij = a[i][j].clone();
        if !pivots.is_empty() {
            let pv = k.mul(&aij, &a[0][pivots[0]]);
            let pv = exquo(k, &pv, &d)?;
            for (ip, &jp) in pivots.iter().enumerate() {
                a[ip][jp] = pv.clone();
            }
        }
        for &jnp in &no_pivots {
            for row in a.iter_mut().take(i) {
                if !row[jnp].is_zero() {
                    let v = k.mul(&row[jnp], &aij);
                    row[jnp] = exquo(k, &v, &d)?;
                }
            }
        }
        let ai = a[i].clone();
        for (jp, aj) in a.iter_mut().enumerate() {
            if jp == i {
                continue;
            }
            for kp in j + 1..n {
                let v = k.sub(&k.mul(&aij, &aj[kp]), &k.mul(&aj[j], &ai[kp]));
                aj[kp] = exquo(k, &v, &d)?;
            }
            aj[j] = k.zero();
        }
        pivots.push(j);
        i += 1;
        if i >= m {
            break;
        }
        d = if k.is_one(&aij) { None } else { Some(aij) };
    }
    let denom = match pivots.first() {
        None => k.one(),
        Some(&p) => a[0][p].clone(),
    };
    Ok((denom, pivots))
}

/// `ddm_idet(a, K)`: the determinant by Bareiss's algorithm, in place.
pub fn idet(a: &mut Rows, k: &Dom) -> DMResult<Coef> {
    let m = a.len();
    if m == 0 {
        return Ok(k.one());
    }
    let n = a[0].len();
    let mut uf = k.one();
    for kk in 0..n.saturating_sub(1) {
        if a[kk][kk].is_zero() {
            match (kk + 1..n).find(|&i| !a[i][kk].is_zero()) {
                Some(i) => {
                    a.swap(kk, i);
                    uf = k.neg(&uf);
                }
                None => return Ok(k.zero()),
            }
        }
        let akkm1 = if kk > 0 {
            a[kk - 1][kk - 1].clone()
        } else {
            k.one()
        };
        for i in kk + 1..n {
            for j in kk + 1..n {
                let v = k.sub(&k.mul(&a[i][j], &a[kk][kk]), &k.mul(&a[i][kk], &a[kk][j]));
                a[i][j] = k.exquo(&v, &akkm1)?;
            }
        }
    }
    Ok(k.mul(&uf, &a[m - 1][n - 1]))
}

/// `ddm_iinv(ainv, a, K)`: the inverse over a field.
pub fn iinv(a: &[Vec<Coef>], k: &Dom) -> DMResult<Rows> {
    if !k.is_field() {
        return Err(DMError::Domain("Not a field".into()));
    }
    let m = a.len();
    if m == 0 {
        return Ok(vec![]);
    }
    let n = a[0].len();
    if m != n {
        return Err(DMError::NonSquare(String::new()));
    }
    let mut aug: Rows = a
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut r = row.clone();
            r.extend((0..n).map(|j| if i == j { k.one() } else { k.zero() }));
            r
        })
        .collect();
    let pivots = irref(&mut aug, k, false)?;
    if pivots != (0..n).collect::<Vec<_>>() {
        return Err(DMError::NonInvertible(
            "Matrix det == 0; not invertible.".into(),
        ));
    }
    Ok(aug.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// `ddm_ilu(a)`: the LU decomposition in place; the row swaps.
#[allow(clippy::needless_range_loop)]
pub fn ilu(a: &mut Rows, k: &Dom) -> DMResult<Vec<(usize, usize)>> {
    let m = a.len();
    if m == 0 {
        return Ok(vec![]);
    }
    let n = a[0].len();
    let mut swaps = vec![];
    for i in 0..m.min(n) {
        if a[i][i].is_zero() {
            match (i + 1..m).find(|&ip| !a[ip][i].is_zero()) {
                Some(ip) => {
                    swaps.push((i, ip));
                    a.swap(i, ip);
                }
                None => continue,
            }
        }
        for j in i + 1..m {
            let l_ji = k.exquo(&a[j][i], &a[i][i])?;
            a[j][i] = l_ji.clone();
            for kk in i + 1..n {
                a[j][kk] = k.sub(&a[j][kk], &k.mul(&l_ji, &a[i][kk]));
            }
        }
    }
    Ok(swaps)
}

/// `ddm_ilu_split(L, U, K)`.
pub fn ilu_split(l: &mut Rows, u: &mut Rows, k: &Dom) -> DMResult<Vec<(usize, usize)>> {
    let m = u.len();
    if m == 0 {
        return Ok(vec![]);
    }
    let n = u[0].len();
    let swaps = ilu(u, k)?;
    for i in 1..m {
        let j = i.min(n);
        for c in 0..j {
            l[i][c] = u[i][c].clone();
            u[i][c] = k.zero();
        }
    }
    Ok(swaps)
}

/// `ddm_ilu_solve(x, L, U, swaps, b)`: the solution of `L*U*x = P*b`.
pub fn ilu_solve(
    l: &[Vec<Coef>],
    u: &[Vec<Coef>],
    swaps: &[(usize, usize)],
    b: &[Vec<Coef>],
    xcols: usize,
    k: &Dom,
) -> DMResult<Rows> {
    let m = u.len();
    let n = u.first().map_or(0, Vec::len);
    let mut x = vec![vec![k.zero(); xcols]; n];
    if m == 0 {
        return Ok(x);
    }
    let m2 = b.len();
    if m2 == 0 {
        return Err(DMError::Shape("Shape mismtch".into()));
    }
    let o = b[0].len();
    if m != m2 {
        return Err(DMError::Shape("Shape mismtch".into()));
    }
    if m < n {
        return Err(DMError::NotImplemented("Underdetermined".into()));
    }
    let mut b: Rows = b.to_vec();
    for &(i1, i2) in swaps {
        b.swap(i1, i2);
    }
    let mut y = vec![vec![k.zero(); o]; m];
    for kk in 0..o {
        for i in 0..m {
            let mut rhs = b[i][kk].clone();
            for j in 0..i {
                rhs = k.sub(&rhs, &k.mul(&l[i][j], &y[j][kk]));
            }
            y[i][kk] = rhs;
        }
    }
    if m > n {
        for row in y.iter().take(m).skip(n) {
            if row.iter().any(|v| !v.is_zero()) {
                return Err(DMError::NonInvertible(String::new()));
            }
        }
    }
    for kk in 0..o {
        for i in (0..n).rev() {
            if u[i][i].is_zero() {
                return Err(DMError::NonInvertible(String::new()));
            }
            let mut rhs = y[i][kk].clone();
            for j in i + 1..n {
                rhs = k.sub(&rhs, &k.mul(&u[i][j], &x[j][kk]));
            }
            x[i][kk] = k.exquo(&rhs, &u[i][i])?;
        }
    }
    Ok(x)
}

/// `ddm_berk(M, K)`: the characteristic polynomial's coefficients (a
/// column vector) by Berkowitz's algorithm.
pub fn berk(mm: &[Vec<Coef>], k: &Dom) -> DMResult<Rows> {
    let m = mm.len();
    if m == 0 {
        return Ok(vec![vec![k.one()]]);
    }
    let n = mm[0].len();
    if m != n {
        return Err(DMError::Shape("Not square".into()));
    }
    if n == 1 {
        return Ok(vec![vec![k.one()], vec![k.neg(&mm[0][0])]]);
    }
    let a = mm[0][0].clone();
    let r: Rows = vec![mm[0][1..].to_vec()];
    let mut c: Rows = mm[1..].iter().map(|row| vec![row[0].clone()]).collect();
    let am: Rows = mm[1..].iter().map(|row| row[1..].to_vec()).collect();
    let q = berk(&am, k)?;
    let mut t: Rows = vec![vec![k.zero(); n]; n + 1];
    for i in 0..n {
        t[i][i] = k.one();
        t[i + 1][i] = k.neg(&a);
    }
    let mut anc: Rows = c.clone();
    for i in 2..=n {
        if i > 2 {
            c = anc;
            anc = vec![vec![k.zero()]; c.len()];
            imatmul(&mut anc, &am, &c, k);
        }
        let mut ranc = vec![vec![k.zero()]];
        imatmul(&mut ranc, &r, &anc, k);
        for j in 0..=n - i {
            t[i + j][j] = k.neg(&ranc[0][0]);
        }
    }
    let mut qout = vec![vec![k.zero()]; n + 1];
    imatmul(&mut qout, &t, &q, k);
    Ok(qout)
}

#[cfg(test)]
#[path = "dense/exact_product_tests.rs"]
mod exact_product_tests;

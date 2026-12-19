//! The same ordered LLL steps with integral Gram determinants instead of
//! normalized rational coordinates. No approximate decisions are introduced.

use super::*;
use num_traits::One as _;

/// Certify that ordered LLL will not change this basis, without computing
/// Gram determinants. A failed bound says nothing; use exact elimination.
fn already_reduced(x: &DMat, delta: &Q) -> Option<()> {
    // Keep the preliminary dot products cheap and bound their accumulation
    // in i64 (at most 128 products of signed 16-bit entries).
    if x.rows < 2 || x.cols > 128 {
        return None;
    }
    let rows =
        x.a.iter()
            .map(|row| {
                row.iter()
                    .map(|c| match c {
                        Coef::Int(n) => n.to_i16().map(i64::from),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .collect::<Option<Vec<_>>>()?;
    let dot = |a: &[i64], b: &[i64]| a.iter().zip(b).map(|(u, v)| u * v).sum::<i64>();
    let diagonal: Vec<_> = rows.iter().map(|row| dot(row, row)).collect();
    let mut sums = vec![0i64; x.rows];
    let mut max_cross = 0;
    for (i, row) in rows.iter().enumerate() {
        for (j, other) in rows[..i].iter().enumerate() {
            let cross = dot(row, other).abs();
            sums[i] += cross;
            sums[j] += cross;
            max_cross = max_cross.max(cross);
        }
    }
    // Gershgorin bounds every leading Gram block G below by L*I.
    let l = diagonal.iter().zip(&sums).map(|(d, s)| d - s).min()?;
    if l <= 0 {
        return None;
    }
    // In projecting out previous rows the correction to any Gram entry
    // is c_i^T G^-1 c_j. Its magnitude is <= max ||c_i||² / L, and
    // ||c_i||² <= max_cross * max_row_sum. Round the bound up in integers.
    let correction = (i128::from(max_cross) * i128::from(sums.into_iter().max()?)
        + i128::from(l - 1))
        / i128::from(l);
    let min_norm = i128::from(*diagonal.iter().min()?) - correction;
    let max_norm = *diagonal.iter().max()?;
    // Thus |mu| <= (max_cross + correction) / min_norm, and every
    // Gram-Schmidt squared norm lies in [min_norm, max_norm]. These
    // sufficient size-reduction and Lovasz tests never need float rounding.
    if 2 * (i128::from(max_cross) + correction) > min_norm
        || BigInt::from(min_norm) * delta.denom() < delta.numer() * max_norm
    {
        return None;
    }
    Some(())
}

fn exact_div(a: BigInt, b: &BigInt) -> BigInt {
    super::exact::divide(a, b)
}

/// Apply an exact row operation without rebuilding zero columns.
fn subtract_row_multiple(rows: &mut [Vec<BigInt>], k: usize, j: usize, r: &BigInt) {
    let (earlier, target) = rows.split_at_mut(k);
    let add = r == &BigInt::from(-1);
    let subtract = r.is_one();
    for (a, b) in target[0].iter_mut().zip(&earlier[j]) {
        if b.is_zero() {
            continue;
        }
        if add {
            *a += b;
        } else if subtract {
            *a -= b;
        } else {
            *a -= r * b;
        }
    }
}

/// `d[j] = product(g[0..=j])`, `lambda[i][j] = mu[i][j] * d[j]`.
/// Bareiss elimination on the integer Gram matrix computes these without
/// the coordinate Gram-Schmidt algorithm's per-coordinate rational gcds.
fn gram(
    y: &[Vec<BigInt>],
    n: usize,
    scale_sq: &BigInt,
) -> DMResult<(Vec<BigInt>, Vec<Vec<BigInt>>)> {
    #[cfg(test)]
    let _stage = bela_polys::factor_profile::span("lll.gram");
    #[cfg(test)]
    if bela_polys::factor_profile::reference_division() {
        return general_gram(y, n, scale_sq);
    }
    if let Some(gram) = arrowhead_gram(y, n, scale_sq) {
        return Ok(gram);
    }
    general_gram(y, n, scale_sq)
}

/// Initial recombination lattices have rows (s*e_i, v_i), followed by
/// (0, M). Their leading Gram determinants are
/// s^(2*j) * (s^2 + sum(v_i^2, i <= j)); the scaled off-diagonal
/// projections are s^(2*j)*v_i*v_j. No elimination divisions are needed.
/// Validate the entire structure, not its origin or an operation label.
fn arrowhead_gram(
    y: &[Vec<BigInt>],
    n: usize,
    scale_sq: &BigInt,
) -> Option<(Vec<BigInt>, Vec<Vec<BigInt>>)> {
    let m = y.len();
    if m < 2 || m != n {
        return None;
    }
    let last = m - 1;
    let s = &y[0][0];
    if s.is_zero()
        || y[last][last].is_zero()
        || y.iter().enumerate().any(|(i, row)| {
            row.iter().enumerate().any(|(j, c)| {
                if j == last {
                    false
                } else if i == j {
                    c != s
                } else {
                    !c.is_zero()
                }
            })
        })
    {
        return None;
    }
    let square = s * s;
    let step = &square / scale_sq;
    let mut sum = square;
    let mut power = BigInt::one();
    let mut d = vec![BigInt::zero(); m];
    let mut lambda = vec![vec![BigInt::zero(); m]; m];
    for j in 0..last {
        sum += &y[j][last] * &y[j][last];
        d[j] = &power * &sum;
        let cross = &power * &y[j][last];
        for i in j + 1..m {
            lambda[i][j] = &cross * &y[i][last];
        }
        power *= &step;
    }
    d[last] = power * &y[last][last] * &y[last][last];
    Some((d, lambda))
}

/// A bordered Gram minor in column j uses j+1 ambient columns in
/// each Cauchy–Binet term. At least j are divisible by the column scale,
/// so both d[j] and lambda[i][j] may be stored divided by scale_sq^j.
/// In the Bareiss recurrence these powers cancel except at the first
/// pivot, where the eliminated minor must be divided by scale_sq.
fn general_gram(
    y: &[Vec<BigInt>],
    n: usize,
    scale_sq: &BigInt,
) -> DMResult<(Vec<BigInt>, Vec<Vec<BigInt>>)> {
    let m = y.len();
    let mut d = vec![BigInt::zero(); m];
    let mut lambda = vec![vec![BigInt::zero(); m]; m];
    for i in 0..m {
        for j in 0..=i {
            let mut v: BigInt = (0..n).map(|z| &y[i][z] * &y[j][z]).sum();
            for k in 0..j {
                let denominator = if k == 0 { scale_sq } else { &d[k - 1] };
                v = exact_div(&d[k] * v - &lambda[i][k] * &lambda[j][k], denominator);
            }
            if i == j {
                if v.is_zero() && m > 1 {
                    return Err(DMError::Rank(DEPENDENT.into()));
                }
                d[i] = v;
            } else {
                lambda[i][j] = v;
            }
        }
    }
    Ok((d, lambda))
}

#[allow(clippy::needless_range_loop)]
pub(super) fn reduce(
    x: &DMat,
    delta: &Q,
    transform: bool,
    removal_bound: Option<&BigInt>,
) -> DMResult<(DMat, Option<DMat>)> {
    reduce_scaled(x, delta, transform, removal_bound, &BigInt::one())
}

#[allow(clippy::needless_range_loop)]
pub(super) fn reduce_scaled(
    x: &DMat,
    delta: &Q,
    transform: bool,
    removal_bound: Option<&BigInt>,
    scale_sq: &BigInt,
) -> DMResult<(DMat, Option<DMat>)> {
    #[cfg(test)]
    let unscaled = BigInt::one();
    #[cfg(test)]
    let scale_sq = if bela_polys::factor_profile::reference_division() {
        &unscaled
    } else {
        scale_sq
    };
    #[cfg(test)]
    let _stage = bela_polys::factor_profile::span("lll.reduce");
    if Q::new(1.into(), 4.into()) >= *delta || *delta >= qi(1) {
        return Err(DMError::Value("delta must lie in range (0.25, 1)".into()));
    }
    if x.rows > x.cols {
        return Err(DMError::Shape(
            "input matrix must have shape (m, n) with m <= n".into(),
        ));
    }
    if x.dom != Dom::ZZ {
        return Err(DMError::Domain("input matrix domain must be ZZ".into()));
    }
    let (m, n) = (x.rows, x.cols);
    if removal_bound.is_none() && already_reduced(x, delta).is_some() {
        return Ok((x.clone(), transform.then(|| DMat::eye(m, m, &Dom::ZZ))));
    }
    let mut y: Vec<Vec<BigInt>> = x.a.iter().map(|r| r.iter().map(as_int).collect()).collect();
    let (mut d, mut lambda) = gram(&y, n, scale_sq)?;
    let mut t: Option<Vec<Vec<BigInt>>> = transform.then(|| {
        (0..m)
            .map(|i| (0..m).map(|j| BigInt::from(i == j)).collect())
            .collect()
    });
    let small = |lambda: &[Vec<BigInt>], d: &[BigInt], k: usize, j: usize| {
        let a = lambda[k][j].magnitude();
        let b = d[j].magnitude();
        if a.is_zero() {
            return true;
        }
        match (a.bits() + 1).cmp(&b.bits()) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => (a << 1usize) <= *b,
        }
    };
    let reduce_row = |y: &mut Vec<Vec<BigInt>>,
                      lambda: &mut Vec<Vec<BigInt>>,
                      d: &[BigInt],
                      t: &mut Option<Vec<Vec<BigInt>>>,
                      k: usize,
                      j: usize| {
        let r = if removal_bound.is_some() {
            // The omitted half for odd d cannot cross an integer multiple
            // of d; lambda and d are integers and d is positive.
            (&lambda[k][j] + (&d[j] >> 1usize)).div_floor(&d[j])
        } else {
            // Preserve the public source's float-rounded floor(mu + 1/2),
            // including ties and its overflow behavior, not exact rounding.
            closest_integer(&Q::new(lambda[k][j].clone(), d[j].clone()))
        };
        subtract_row_multiple(y, k, j, &r);
        let (earlier, target) = lambda.split_at_mut(k);
        for (a, b) in target[0][..j].iter_mut().zip(&earlier[j][..j]) {
            if !b.is_zero() {
                *a -= &r * b;
            }
        }
        target[0][j] -= &r * &d[j];
        if let Some(t) = t {
            subtract_row_multiple(t, k, j, &r);
        }
    };
    let mut k = 1;
    let mut steps = 0;
    while k < m {
        steps += 1;
        if removal_bound.is_some() && steps > 100_000 {
            return Err(DMError::Value("recombination LLL work limit".into()));
        }
        if !small(&lambda, &d, k, k - 1) {
            reduce_row(&mut y, &mut lambda, &d, &mut t, k, k - 1);
        }
        // The two terms lose the same scale powers except for k=1,
        // where the implicit previous Gram determinant is one.
        let previous = if k == 1 { scale_sq } else { &d[k - 2] };
        let numerator = &d[k] * previous + &lambda[k][k - 1] * &lambda[k][k - 1];
        if &numerator * delta.denom() >= delta.numer() * &d[k - 1] * &d[k - 1] {
            for j in (0..k.saturating_sub(1)).rev() {
                if !small(&lambda, &d, k, j) {
                    reduce_row(&mut y, &mut lambda, &d, &mut t, k, j);
                }
            }
            k += 1;
        } else {
            if numerator.is_zero() {
                return Err(DMError::Rank(DEPENDENT.into()));
            }
            let old_d = super::exact::Divisor::new(&d[k - 1]);
            let pivot = super::exact::Divisor::new(&d[k]);
            let new_d = old_d.divide(numerator);
            y.swap(k, k - 1);
            let (through_k, later) = lambda.split_at_mut(k + 1);
            let (earlier, row) = through_k.split_at_mut(k);
            row[0][..k - 1].swap_with_slice(&mut earlier[k - 1][..k - 1]);
            let cross = &row[0][k - 1];
            for row in later {
                // Both exact divisions would return zero for a zero pair.
                if row[k - 1].is_zero() && row[k].is_zero() {
                    continue;
                }
                let old_b = std::mem::take(&mut row[k]);
                let new_b = old_d.divide(&d[k] * &row[k - 1] - cross * &old_b);
                row[k - 1] = pivot.divide(cross * &new_b + &new_d * old_b);
                row[k] = new_b;
            }
            d[k - 1] = new_d;
            if let Some(t) = &mut t {
                t.swap(k, k - 1);
            }
            k = (k - 1).max(1);
        }
    }
    let to_dm = |v: Vec<Vec<BigInt>>, rows: usize, cols: usize| {
        DMat::new(
            v.into_iter()
                .map(|r| r.into_iter().map(Coef::Int).collect())
                .collect(),
            rows,
            cols,
            Dom::ZZ,
        )
    };
    let tm = t.map(|t| to_dm(t, m, m));
    if let Some(bound) = removal_bound {
        while match d.as_slice() {
            [] => false,
            [first] => first > bound,
            [.., previous, last] => last * scale_sq > bound * previous,
        } {
            d.pop();
            y.pop();
        }
    }
    let rows = y.len();
    Ok((to_dm(y, rows, n), tm))
}

#[cfg(test)]
#[path = "fraction_free/tests.rs"]
mod tests;

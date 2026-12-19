//! The unscaled-B, integer-multiplier reduction against mpmath's
//! literal fixed-point formulation (the previous port), case by case.
use super::*;

fn round_fixed(x: &Int, prec: i64) -> Int {
    shl(&shr(&(x + shl(&Int::one(), prec - 1)), prec), prec)
}

#[allow(clippy::needless_range_loop)]
fn old_pslq(
    x: &[Mpf],
    prec: i64,
    tol: Option<&Mpf>,
    maxcoeff: &Int,
    maxsteps: usize,
) -> MpResult<Option<Vec<Int>>> {
    let n = x.len();
    if n < 2 {
        return Err(MpError::Value("n cannot be less than 2"));
    }
    if prec < 53 {
        return Err(MpError::Value("prec cannot be less than 53"));
    }
    let target = (prec as f64 * 0.75) as i64;
    let tol = match tol {
        None => mpf_pow_int(&Mpf::two(), &Int::from(-target), prec, RND)?,
        Some(t) => t.clone(),
    };
    let extra = 60;
    let prec = prec + extra;
    let tol = to_fixed(&tol, prec);
    assert!(!tol.is_zero(), "pslq: zero tolerance");
    // 1-based, as in Bailey's pseudocode
    let mut xs = vec![Int::zero()];
    for xk in x {
        xs.push(to_fixed(&mpf_pos(xk, prec - extra, RND), prec));
    }
    let x = xs;
    let minx = x[1..].iter().map(Int::abs).min().unwrap();
    if minx.is_zero() {
        return Err(MpError::Value("PSLQ requires a vector of nonzero numbers"));
    }
    if minx < tol.div_floor(&Int::from(100)) {
        return Ok(None);
    }
    let g = sqrt_fixed(&(shl(&Int::from(4), prec) / Int::from(3)), prec);
    let one = shl(&Int::one(), prec);
    let mut a = vec![vec![Int::zero(); n + 1]; n + 1];
    let mut b = vec![vec![Int::zero(); n + 1]; n + 1];
    let mut h = vec![vec![Int::zero(); n + 1]; n + 1];
    for i in 1..=n {
        a[i][i] = one.clone();
        b[i][i] = one.clone();
    }
    let mut s = vec![Int::zero(); n + 1];
    for k in 1..=n {
        let mut t = Int::zero();
        for xj in &x[k..=n] {
            t += shr(&(xj * xj), prec);
        }
        s[k] = sqrt_fixed(&t, prec);
    }
    let t = s[1].clone();
    let mut y = x.clone();
    for k in 1..=n {
        y[k] = fdiv(&shl(&x[k], prec), &t)?;
        s[k] = fdiv(&shl(&s[k], prec), &t)?;
    }
    for i in 1..=n {
        for j in i + 1..n {
            h[i][j] = Int::zero();
        }
        if i < n {
            h[i][i] = if s[i].is_zero() {
                Int::zero()
            } else {
                fdiv(&shl(&s[i + 1], prec), &s[i])?
            };
        }
        for j in 1..i {
            let sjj1 = &s[j] * &s[j + 1];
            h[i][j] = if sjj1.is_zero() {
                Int::zero()
            } else {
                fdiv(&shl(&(-&y[i] * &y[j]), prec), &sjj1)?
            };
        }
    }
    for i in 2..=n {
        for j in (1..i).rev() {
            if h[j][j].is_zero() {
                continue;
            }
            let t = round_fixed(&fdiv(&shl(&h[i][j], prec), &h[j][j])?, prec);
            y[j] = &y[j] + shr(&(&t * &y[i]), prec);
            for k in 1..=j {
                h[i][k] = &h[i][k] - shr(&(&t * &h[j][k]), prec);
            }
            for k in 1..=n {
                a[i][k] = &a[i][k] - shr(&(&t * &a[j][k]), prec);
                b[k][j] = &b[k][j] + shr(&(&t * &b[k][i]), prec);
            }
        }
    }
    for _rep in 0..maxsteps {
        // Step 1
        let mut m = 0usize;
        let mut szmax = Int::from(-1);
        for i in 1..n {
            let sz = shr(
                &(num_traits::pow(g.clone(), i) * h[i][i].abs()),
                prec * (i as i64 - 1),
            );
            if sz > szmax {
                m = i;
                szmax = sz;
            }
        }
        // Step 2
        y.swap(m, m + 1);
        h.swap(m, m + 1);
        a.swap(m, m + 1);
        for row in b.iter_mut().skip(1) {
            row.swap(m, m + 1);
        }
        // Step 3
        if m + 2 <= n {
            let t0 = sqrt_fixed(
                &shr(&(&h[m][m] * &h[m][m] + &h[m][m + 1] * &h[m][m + 1]), prec),
                prec,
            );
            if t0.is_zero() {
                break;
            }
            let t1 = fdiv(&shl(&h[m][m], prec), &t0)?;
            let t2 = fdiv(&shl(&h[m][m + 1], prec), &t0)?;
            for row in h.iter_mut().take(n + 1).skip(m) {
                let t3 = row[m].clone();
                let t4 = row[m + 1].clone();
                row[m] = shr(&(&t1 * &t3 + &t2 * &t4), prec);
                row[m + 1] = shr(&(-&t2 * &t3 + &t1 * &t4), prec);
            }
        }
        // Step 4
        for i in m + 1..=n {
            for j in (1..=(i - 1).min(m + 1)).rev() {
                if h[j][j].is_zero() {
                    break;
                }
                let t = round_fixed(&fdiv(&shl(&h[i][j], prec), &h[j][j])?, prec);
                y[j] = &y[j] + shr(&(&t * &y[i]), prec);
                for k in 1..=j {
                    h[i][k] = &h[i][k] - shr(&(&t * &h[j][k]), prec);
                }
                for k in 1..=n {
                    a[i][k] = &a[i][k] - shr(&(&t * &a[j][k]), prec);
                    b[k][j] = &b[k][j] + shr(&(&t * &b[k][i]), prec);
                }
            }
        }
        for i in 1..=n {
            let err = y[i].abs();
            if err < tol {
                let vec: Vec<Int> = (1..=n)
                    .map(|j| shr(&round_fixed(&b[j][i], prec), prec))
                    .collect();
                if vec.iter().map(Int::abs).max().unwrap() < *maxcoeff {
                    return Ok(Some(vec));
                }
            }
        }
        let recnorm = h[1..]
            .iter()
            .flat_map(|row| row[1..].iter())
            .map(Int::abs)
            .max()
            .unwrap();
        if recnorm.is_zero() {
            // norm = inf
            break;
        }
        let norm = shr(&(shl(&Int::one(), 2 * prec) / &recnorm), prec).div_floor(&Int::from(100));
        if norm >= *maxcoeff {
            break;
        }
    }
    Ok(None)
}

fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) as f64) / ((1u64 << 53) as f64)
}

#[test]
fn integer_multiplier_reduction_matches_fixed_point_reduction() {
    let mut state = 7u64;
    let mut vectors: Vec<Vec<Mpf>> = Vec::new();
    let f = |v: f64| from_float(v, 53, RND);
    for _ in 0..120 {
        let n = 2 + (lcg(&mut state) * 4.0) as usize;
        vectors.push((0..n).map(|_| f(lcg(&mut state) * 2.0 - 1.0)).collect());
    }
    for p in 1..30i64 {
        for q in 1..12i64 {
            let x = p as f64 / q as f64 + if p % 3 == 0 { 0.0 } else { 1e-13 };
            vectors.push(vec![f(x), f(1.0)]);
        }
    }
    for k in 2..40 {
        let t = (k as f64).sqrt() * 0.5 + 0.25;
        vectors.push(vec![f(1.0), f(t), f(t * t)]);
        let l = (k as f64).ln();
        vectors.push(vec![
            f(l),
            f(2f64.ln()),
            f(3f64.ln()),
            f(5f64.ln()),
            f(7f64.ln()),
        ]);
    }
    let mut found = 0;
    for prec in [53, 64, 100, 160] {
        for tol in [None, Some(from_float(1e-10, 53, RND))] {
            for v in &vectors {
                let new = pslq(v, prec, tol.as_ref(), &Int::from(1000), 100);
                let old = old_pslq(v, prec, tol.as_ref(), &Int::from(1000), 100);
                match (new, old) {
                    (Ok(a), Ok(b)) => {
                        found += usize::from(a.is_some());
                        assert_eq!(a, b, "prec {prec}");
                    }
                    (a, b) => assert_eq!(a.is_ok(), b.is_ok()),
                }
            }
        }
    }
    assert!(found > 100, "too few relations exercised: {found}");
}

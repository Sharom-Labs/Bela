//! A word-sized path for the dense univariate functions over `ZZ`.
//!
//! Each function mirrors its [`crate::densearith`] / [`crate::densetools`]
//! counterpart step for step on `i64` coefficients, with checked
//! arithmetic: `None` when an intermediate value leaves the `i64` range,
//! and the caller then runs the general function on `Coef::Int`s. The
//! results are equal to the general functions' (the same coefficients,
//! the same stripping), without a big-integer allocation per coefficient.

/// `dup_strip` of a vector.
fn strip(mut f: Vec<i64>) -> Vec<i64> {
    let i = f.iter().take_while(|&&c| c == 0).count();
    if i > 0 {
        f.drain(..i);
    }
    f
}

/// `op` on each coefficient, into a vector of the right size.
fn map(f: &[i64], op: impl Fn(i64) -> Option<i64>) -> Option<Vec<i64>> {
    let mut h = Vec::with_capacity(f.len());
    for &a in f {
        h.push(op(a)?);
    }
    Some(h)
}

/// `op` on the pairs of coefficients of two equally long polynomials.
fn zip(f: &[i64], g: &[i64], op: fn(i64, i64) -> Option<i64>) -> Option<Vec<i64>> {
    let mut h = Vec::with_capacity(f.len());
    for (&a, &b) in f.iter().zip(g) {
        h.push(op(a, b)?);
    }
    Some(h)
}

/// `dup_add_term(f, c, i, ZZ)`.
pub fn dup_add_term(f: &[i64], c: i64, i: usize) -> Option<Vec<i64>> {
    term(f, c, i, i64::checked_add, c)
}

/// `dup_sub_term(f, c, i, ZZ)`.
pub fn dup_sub_term(f: &[i64], c: i64, i: usize) -> Option<Vec<i64>> {
    term(f, c, i, i64::checked_sub, c.checked_neg()?)
}

fn term(
    f: &[i64],
    c: i64,
    i: usize,
    op: fn(i64, i64) -> Option<i64>,
    lead: i64,
) -> Option<Vec<i64>> {
    if c == 0 {
        return Some(f.to_vec());
    }
    let n = f.len();
    if n > 0 && i == n - 1 {
        let mut h = f.to_vec();
        h[0] = op(f[0], c)?;
        return Some(strip(h));
    }
    if i >= n {
        let mut h = Vec::with_capacity(i + 1);
        h.push(lead);
        h.extend(std::iter::repeat_n(0, i - n));
        h.extend_from_slice(f);
        return Some(h);
    }
    let m = n - i - 1;
    let mut h = f.to_vec();
    h[m] = op(f[m], c)?;
    Some(h)
}

/// `dup_mul_term(f, c, i, ZZ)`.
pub fn dup_mul_term(f: &[i64], c: i64, i: usize) -> Option<Vec<i64>> {
    if c == 0 || f.is_empty() {
        return Some(vec![]);
    }
    let mut h = Vec::with_capacity(f.len() + i);
    for &a in f {
        h.push(a.checked_mul(c)?);
    }
    h.extend(std::iter::repeat_n(0, i));
    Some(h)
}

/// `dup_mul_ground(f, c, ZZ)`.
pub fn dup_mul_ground(f: &[i64], c: i64) -> Option<Vec<i64>> {
    if c == 0 || f.is_empty() {
        return Some(vec![]);
    }
    map(f, |a| a.checked_mul(c))
}

/// `dup_neg(f, ZZ)`.
pub fn dup_neg(f: &[i64]) -> Option<Vec<i64>> {
    map(f, i64::checked_neg)
}

/// `dup_abs(f, ZZ)`.
pub fn dup_abs(f: &[i64]) -> Option<Vec<i64>> {
    map(f, i64::checked_abs)
}

/// `dup_max_norm(f, ZZ)`: the largest absolute value (0 for zero).
pub fn dup_max_norm(f: &[i64]) -> Option<i64> {
    let mut m: Option<i64> = None;
    for &a in f {
        let a = a.checked_abs()?;
        m = Some(match m {
            Some(b) if b >= a => b,
            _ => a,
        });
    }
    Some(m.unwrap_or(0))
}

/// `dup_add(f, g, ZZ)`.
pub fn dup_add(f: &[i64], g: &[i64]) -> Option<Vec<i64>> {
    if f.is_empty() {
        return Some(g.to_vec());
    }
    if g.is_empty() {
        return Some(f.to_vec());
    }
    let (df, dg) = (f.len(), g.len());
    if df == dg {
        let h = zip(f, g, i64::checked_add)?;
        return Some(strip(h));
    }
    let (hi, lo) = if df > dg { (f, g) } else { (g, f) };
    let kk = hi.len() - lo.len();
    let mut h = Vec::with_capacity(hi.len());
    h.extend_from_slice(&hi[..kk]);
    for (&a, &b) in hi[kk..].iter().zip(lo) {
        h.push(a.checked_add(b)?);
    }
    Some(h)
}

/// `dup_sub(f, g, ZZ)`.
pub fn dup_sub(f: &[i64], g: &[i64]) -> Option<Vec<i64>> {
    if f.is_empty() {
        return dup_neg(g);
    }
    if g.is_empty() {
        return Some(f.to_vec());
    }
    let (df, dg) = (f.len(), g.len());
    if df == dg {
        let h = zip(f, g, i64::checked_sub)?;
        return Some(strip(h));
    }
    let mut h = Vec::with_capacity(df.max(dg));
    if df > dg {
        let kk = df - dg;
        h.extend_from_slice(&f[..kk]);
        for (&a, &b) in f[kk..].iter().zip(g) {
            h.push(a.checked_sub(b)?);
        }
    } else {
        let kk = dg - df;
        for &b in &g[..kk] {
            h.push(b.checked_neg()?);
        }
        for (&a, &b) in f.iter().zip(&g[kk..]) {
            h.push(a.checked_sub(b)?);
        }
    }
    Some(h)
}

/// `dup_mul(f, g, ZZ)`.
pub fn dup_mul(f: &[i64], g: &[i64]) -> Option<Vec<i64>> {
    if f == g {
        return dup_sqr(f);
    }
    if f.is_empty() || g.is_empty() {
        return Some(vec![]);
    }
    let (df, dg) = (f.len() - 1, g.len() - 1);
    let mut h = Vec::with_capacity(df + dg + 1);
    for i in 0..=df + dg {
        let mut c: i64 = 0;
        for j in i.saturating_sub(dg)..=df.min(i) {
            c = c.checked_add(f[j].checked_mul(g[i - j])?)?;
        }
        h.push(c);
    }
    Some(strip(h))
}

/// `dup_sqr(f, ZZ)`.
pub fn dup_sqr(f: &[i64]) -> Option<Vec<i64>> {
    if f.is_empty() {
        return Some(vec![]);
    }
    let df = f.len() - 1;
    let mut h = Vec::with_capacity(2 * df + 1);
    for i in 0..=2 * df {
        let mut c: i64 = 0;
        let jmin = i.saturating_sub(df);
        let jmax = i.min(df);
        let n = jmax - jmin + 1;
        for j in jmin..jmin + n / 2 {
            c = c.checked_add(f[j].checked_mul(f[i - j])?)?;
        }
        c = c.checked_add(c)?;
        if n & 1 == 1 {
            let e = f[jmin + n / 2];
            c = c.checked_add(e.checked_mul(e)?)?;
        }
        h.push(c);
    }
    Some(strip(h))
}

/// `dup_pow(f, n, ZZ)`.
pub fn dup_pow(f: &[i64], n: usize) -> Option<Vec<i64>> {
    if n == 0 {
        return Some(vec![1]);
    }
    if n == 1 || f.is_empty() || (f.len() == 1 && f[0] == 1) {
        return Some(f.to_vec());
    }
    let (mut f, mut n) = (f.to_vec(), n);
    let mut g = vec![1];
    loop {
        let m = n;
        n /= 2;
        if m % 2 == 1 {
            g = dup_mul(&g, &f)?;
            if n == 0 {
                break;
            }
        }
        f = dup_sqr(&f)?;
    }
    Some(g)
}

/// `dup_diff(f, m, ZZ)`.
pub fn dup_diff(f: &[i64], m: usize) -> Option<Vec<i64>> {
    if m == 0 {
        return Some(f.to_vec());
    }
    if f.is_empty() || f.len() - 1 < m {
        return Some(vec![]);
    }
    let mut n = (f.len() - 1) as i64;
    let mut deriv = Vec::with_capacity(f.len() - m);
    for &c in &f[..f.len() - m] {
        // `falling(n, m)`: n (n - 1) ... (n - m + 1).
        let mut k = n;
        let mut i = n - 1;
        while i > n - m as i64 {
            k = k.checked_mul(i)?;
            i -= 1;
        }
        deriv.push(k.checked_mul(c)?);
        n -= 1;
    }
    Some(strip(deriv))
}

/// `dup_eval(f, a, ZZ)`: Horner's rule.
pub fn dup_eval(f: &[i64], a: i64) -> Option<i64> {
    if a == 0 {
        return Some(f.last().copied().unwrap_or(0));
    }
    let mut r: i64 = 0;
    for &c in f {
        r = r.checked_mul(a)?.checked_add(c)?;
    }
    Some(r)
}

#[cfg(test)]
#[path = "densesmall/tests.rs"]
mod tests;

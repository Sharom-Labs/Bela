use super::*;

// -- terms and grounds --------------------------------------------------------

/// `dup_add_term(f, c, i, K)`: `f + c*x**i`.
pub fn dup_add_term(f: &[Coef], c: &Coef, i: usize, k: &Dom) -> Vec<Coef> {
    if c.is_zero() {
        return f.to_vec();
    }
    let n = f.len();
    if n > 0 && i == n - 1 {
        let mut h = f.to_vec();
        h[0] = k.add(&f[0], c);
        return dup_strip(h);
    }
    if i >= n {
        let mut h = vec![c.clone()];
        h.extend(std::iter::repeat_n(k.zero(), i - n));
        h.extend_from_slice(f);
        return h;
    }
    let m = n - i - 1;
    let mut h = f.to_vec();
    h[m] = k.add(&f[m], c);
    h
}

/// `dmp_add_term(f, c, i, u, K)`: `f + c*x_0**i` for `c` in `K[X']`.
pub fn dmp_add_term(f: &Dmp, c: &Dmp, i: usize, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        let c = c.leaf();
        let c = c.first().cloned().unwrap_or_else(|| k.zero());
        return Dmp::L(dup_add_term(f.leaf(), &c, i, k));
    }
    let v = u - 1;
    if dmp_zero_p(c, v) {
        return f.clone();
    }
    let fv = f.node();
    let n = fv.len();
    if n > 0 && i == n - 1 {
        let mut h = fv.clone();
        h[0] = dmp_add(&fv[0], c, v, k);
        return dmp_strip(Dmp::N(h), u);
    }
    if i >= n {
        let mut h = vec![c.clone()];
        h.extend(dmp_zeros(i - n, v));
        h.extend_from_slice(fv);
        return Dmp::N(h);
    }
    let m = n - i - 1;
    let mut h = fv.clone();
    h[m] = dmp_add(&fv[m], c, v, k);
    Dmp::N(h)
}

/// `dup_sub_term(f, c, i, K)`: `f - c*x**i`.
pub fn dup_sub_term(f: &[Coef], c: &Coef, i: usize, k: &Dom) -> Vec<Coef> {
    if c.is_zero() {
        return f.to_vec();
    }
    let n = f.len();
    if n > 0 && i == n - 1 {
        let mut h = f.to_vec();
        h[0] = k.sub(&f[0], c);
        return dup_strip(h);
    }
    if i >= n {
        let mut h = vec![k.neg(c)];
        h.extend(std::iter::repeat_n(k.zero(), i - n));
        h.extend_from_slice(f);
        return h;
    }
    let m = n - i - 1;
    let mut h = f.to_vec();
    h[m] = k.sub(&f[m], c);
    h
}

/// `dmp_sub_term(f, c, i, u, K)`.
pub fn dmp_sub_term(f: &Dmp, c: &Dmp, i: usize, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        let c = c.leaf();
        let c = c.first().cloned().unwrap_or_else(|| k.zero());
        return Dmp::L(dup_add_term(f.leaf(), &k.neg(&c), i, k));
    }
    let v = u - 1;
    if dmp_zero_p(c, v) {
        return f.clone();
    }
    let fv = f.node();
    let n = fv.len();
    if n > 0 && i == n - 1 {
        let mut h = fv.clone();
        h[0] = dmp_sub(&fv[0], c, v, k);
        return dmp_strip(Dmp::N(h), u);
    }
    if i >= n {
        let mut h = vec![dmp_neg(c, v, k)];
        h.extend(dmp_zeros(i - n, v));
        h.extend_from_slice(fv);
        return Dmp::N(h);
    }
    let m = n - i - 1;
    let mut h = fv.clone();
    h[m] = dmp_sub(&fv[m], c, v, k);
    Dmp::N(h)
}

/// `dup_mul_term(f, c, i, K)`: `f*c*x**i`.
pub fn dup_mul_term(f: &[Coef], c: &Coef, i: usize, k: &Dom) -> Vec<Coef> {
    if c.is_zero() || f.is_empty() {
        return vec![];
    }
    bela_par::work::leave_sometimes();
    let mut h: Vec<Coef> = f.iter().map(|cf| k.mul(cf, c)).collect();
    h.extend(std::iter::repeat_n(k.zero(), i));
    h
}

/// `dmp_mul_term(f, c, i, u, K)` for `c` in `K[X']`.
pub fn dmp_mul_term(f: &Dmp, c: &Dmp, i: usize, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        let c = c.leaf();
        let c = c.first().cloned().unwrap_or_else(|| k.zero());
        return Dmp::L(dup_mul_term(f.leaf(), &c, i, k));
    }
    let v = u - 1;
    if dmp_zero_p(f, u) {
        return f.clone();
    }
    if dmp_zero_p(c, v) {
        return dmp_zero(u);
    }
    let mut h: Vec<Dmp> = f.node().iter().map(|cf| dmp_mul(cf, c, v, k)).collect();
    h.extend(dmp_zeros(i, v));
    Dmp::N(h)
}

/// `dup_add_ground(f, c, K)` and `dmp_add_ground(f, c, u, K)`.
pub fn dup_add_ground(f: &[Coef], c: &Coef, k: &Dom) -> Vec<Coef> {
    dup_add_term(f, c, 0, k)
}

pub fn dmp_add_ground(f: &Dmp, c: &Coef, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_add_ground(f.leaf(), c, k));
    }
    dmp_add_term(f, &crate::densebasic::dmp_ground(c, u - 1), 0, u, k)
}

/// `dup_sub_ground(f, c, K)` and `dmp_sub_ground(f, c, u, K)`.
pub fn dup_sub_ground(f: &[Coef], c: &Coef, k: &Dom) -> Vec<Coef> {
    dup_sub_term(f, c, 0, k)
}

pub fn dmp_sub_ground(f: &Dmp, c: &Coef, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_sub_ground(f.leaf(), c, k));
    }
    dmp_sub_term(f, &crate::densebasic::dmp_ground(c, u - 1), 0, u, k)
}

/// `dup_mul_ground(f, c, K)`.
pub fn dup_mul_ground(f: &[Coef], c: &Coef, k: &Dom) -> Vec<Coef> {
    if c.is_zero() || f.is_empty() {
        return vec![];
    }
    bela_par::work::leave_sometimes();
    f.iter().map(|cf| k.mul(cf, c)).collect()
}

/// `dmp_mul_ground(f, c, u, K)`.
pub fn dmp_mul_ground(f: &Dmp, c: &Coef, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_mul_ground(f.leaf(), c, k));
    }
    if c.is_zero() {
        return crate::densebasic::dmp_zero(u);
    }
    Dmp::N(
        f.node()
            .iter()
            .map(|cf| dmp_mul_ground(cf, c, u - 1, k))
            .collect(),
    )
}

/// `dup_quo_ground(f, c, K)`.
pub fn dup_quo_ground(f: &[Coef], c: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    if c.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    f.iter().map(|cf| k.quo(cf, c)).collect()
}

/// `dmp_quo_ground(f, c, u, K)`.
pub fn dmp_quo_ground(f: &Dmp, c: &Coef, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_quo_ground(f.leaf(), c, k)?));
    }
    Ok(Dmp::N(
        f.node()
            .iter()
            .map(|cf| dmp_quo_ground(cf, c, u - 1, k))
            .collect::<PResult<_>>()?,
    ))
}

/// `dup_exquo_ground(f, c, K)`.
pub fn dup_exquo_ground(f: &[Coef], c: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    if c.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    f.iter().map(|cf| k.exquo(cf, c)).collect()
}

/// `dmp_exquo_ground(f, c, u, K)`.
pub fn dmp_exquo_ground(f: &Dmp, c: &Coef, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_exquo_ground(f.leaf(), c, k)?));
    }
    Ok(Dmp::N(
        f.node()
            .iter()
            .map(|cf| dmp_exquo_ground(cf, c, u - 1, k))
            .collect::<PResult<_>>()?,
    ))
}

/// `dup_lshift(f, n, K)`: `f*x**n`.
pub fn dup_lshift(f: &[Coef], n: usize, k: &Dom) -> Vec<Coef> {
    if f.is_empty() {
        return vec![];
    }
    let mut h = f.to_vec();
    h.extend(std::iter::repeat_n(k.zero(), n));
    h
}

/// `dup_rshift(f, n, K)`: drop the `n` lowest terms. SymPy's `f[:-n]` is
/// empty for `n == 0`, and so is this.
pub fn dup_rshift(f: &[Coef], n: usize) -> Vec<Coef> {
    if n == 0 {
        return vec![];
    }
    f[..f.len().saturating_sub(n)].to_vec()
}

/// `dup_abs` and `dmp_abs`.
pub fn dup_abs(f: &[Coef], k: &Dom) -> Vec<Coef> {
    f.iter().map(|c| k.abs(c)).collect()
}

pub fn dmp_abs(f: &Dmp, u: usize, k: &Dom) -> Dmp {
    match f {
        Dmp::L(v) => Dmp::L(dup_abs(v, k)),
        Dmp::N(v) => Dmp::N(v.iter().map(|c| dmp_abs(c, u - 1, k)).collect()),
    }
}

/// `dup_neg` and `dmp_neg`.
pub fn dup_neg(f: &[Coef], k: &Dom) -> Vec<Coef> {
    f.iter().map(|c| k.neg(c)).collect()
}

pub fn dmp_neg(f: &Dmp, u: usize, k: &Dom) -> Dmp {
    match f {
        Dmp::L(v) => Dmp::L(dup_neg(v, k)),
        Dmp::N(v) => Dmp::N(v.iter().map(|c| dmp_neg(c, u - 1, k)).collect()),
    }
}

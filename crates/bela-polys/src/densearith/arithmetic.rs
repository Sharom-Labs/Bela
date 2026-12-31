use super::*;

// -- addition and multiplication ----------------------------------------------

/// `dup_add(f, g, K)`.
pub fn dup_add(f: &[Coef], g: &[Coef], k: &Dom) -> Vec<Coef> {
    if f.is_empty() {
        return g.to_vec();
    }
    if g.is_empty() {
        return f.to_vec();
    }
    let (df, dg) = (f.len(), g.len());
    charge_short(df.max(dg), 1);
    if df == dg {
        return dup_strip(f.iter().zip(g).map(|(a, b)| k.add(a, b)).collect());
    }
    let (hi, lo) = if df > dg { (f, g) } else { (g, f) };
    let kk = hi.len() - lo.len();
    let mut h = hi[..kk].to_vec();
    h.extend(hi[kk..].iter().zip(lo).map(|(a, b)| k.add(a, b)));
    h
}

/// `dmp_add(f, g, u, K)`.
pub fn dmp_add(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_add(f.leaf(), g.leaf(), k));
    }
    let df = dmp_degree(f, u);
    if df < 0 {
        return g.clone();
    }
    let dg = dmp_degree(g, u);
    if dg < 0 {
        return f.clone();
    }
    let v = u - 1;
    let (fv, gv) = (f.node(), g.node());
    if df == dg {
        return dmp_strip(
            Dmp::N(
                fv.iter()
                    .zip(gv)
                    .map(|(a, b)| dmp_add(a, b, v, k))
                    .collect(),
            ),
            u,
        );
    }
    let (hi, lo) = if df > dg { (fv, gv) } else { (gv, fv) };
    let kk = hi.len() - lo.len();
    let mut h = hi[..kk].to_vec();
    h.extend(hi[kk..].iter().zip(lo).map(|(a, b)| dmp_add(a, b, v, k)));
    Dmp::N(h)
}

/// `dup_sub(f, g, K)`.
pub fn dup_sub(f: &[Coef], g: &[Coef], k: &Dom) -> Vec<Coef> {
    if f.is_empty() {
        return dup_neg(g, k);
    }
    if g.is_empty() {
        return f.to_vec();
    }
    let (df, dg) = (f.len(), g.len());
    charge_short(df.max(dg), 1);
    if df == dg {
        return dup_strip(f.iter().zip(g).map(|(a, b)| k.sub(a, b)).collect());
    }
    if df > dg {
        let kk = df - dg;
        let mut h = f[..kk].to_vec();
        h.extend(f[kk..].iter().zip(g).map(|(a, b)| k.sub(a, b)));
        h
    } else {
        let kk = dg - df;
        let mut h = dup_neg(&g[..kk], k);
        h.extend(f.iter().zip(&g[kk..]).map(|(a, b)| k.sub(a, b)));
        h
    }
}

/// `dmp_sub(f, g, u, K)`.
pub fn dmp_sub(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_sub(f.leaf(), g.leaf(), k));
    }
    let df = dmp_degree(f, u);
    if df < 0 {
        return dmp_neg(g, u, k);
    }
    let dg = dmp_degree(g, u);
    if dg < 0 {
        return f.clone();
    }
    let v = u - 1;
    let (fv, gv) = (f.node(), g.node());
    if df == dg {
        return dmp_strip(
            Dmp::N(
                fv.iter()
                    .zip(gv)
                    .map(|(a, b)| dmp_sub(a, b, v, k))
                    .collect(),
            ),
            u,
        );
    }
    if df > dg {
        let kk = fv.len() - gv.len();
        let mut h = fv[..kk].to_vec();
        h.extend(fv[kk..].iter().zip(gv).map(|(a, b)| dmp_sub(a, b, v, k)));
        Dmp::N(h)
    } else {
        let kk = gv.len() - fv.len();
        let mut h: Vec<Dmp> = gv[..kk].iter().map(|c| dmp_neg(c, v, k)).collect();
        h.extend(fv.iter().zip(&gv[kk..]).map(|(a, b)| dmp_sub(a, b, v, k)));
        Dmp::N(h)
    }
}

/// `dup_add_mul(f, g, h, K)` and friends.
pub fn dup_add_mul(f: &[Coef], g: &[Coef], h: &[Coef], k: &Dom) -> Vec<Coef> {
    dup_add(f, &dup_mul(g, h, k), k)
}

pub fn dmp_add_mul(f: &Dmp, g: &Dmp, h: &Dmp, u: usize, k: &Dom) -> Dmp {
    dmp_add(f, &dmp_mul(g, h, u, k), u, k)
}

pub fn dup_sub_mul(f: &[Coef], g: &[Coef], h: &[Coef], k: &Dom) -> Vec<Coef> {
    dup_sub(f, &dup_mul(g, h, k), k)
}

pub fn dmp_sub_mul(f: &Dmp, g: &Dmp, h: &Dmp, u: usize, k: &Dom) -> Dmp {
    dmp_sub(f, &dmp_mul(g, h, u, k), u, k)
}

/// `dup_mul(f, g, K)`. (SymPy switches to Karatsuba at degree 100; over
/// exact domains the product is the same.)
/// The integer coefficients of `f` over `ZZ`, if every one is an `Int`.
fn zz_coeffs<'a>(f: &'a [Coef], k: &Dom) -> Option<Vec<&'a num_bigint::BigInt>> {
    if !matches!(k, Dom::ZZ) {
        return None;
    }
    f.iter()
        .map(|c| match c {
            Coef::Int(i) => Some(i),
            _ => None,
        })
        .collect()
}

/// `dup_mul` over `ZZ` through [`zzmul::zz_mul`], when it applies.
fn zz_dup_mul(f: &[Coef], g: &[Coef], k: &Dom) -> Option<Vec<Coef>> {
    let (fs, gs) = (zz_coeffs(f, k)?, zz_coeffs(g, k)?);
    Some(dup_strip(
        zzmul::zz_mul(&fs, &gs).into_iter().map(Coef::Int).collect(),
    ))
}

pub fn dup_mul(f: &[Coef], g: &[Coef], k: &Dom) -> Vec<Coef> {
    if let Some(h) = zz_dup_mul(f, g, k) {
        return h;
    }
    if f == g {
        return dup_sqr(f, k);
    }
    if f.is_empty() || g.is_empty() {
        return vec![];
    }
    let (df, dg) = (f.len() - 1, g.len() - 1);
    let mut h = Vec::with_capacity(df + dg + 1);
    for i in 0..=df + dg {
        bela_par::work::leave_sometimes();
        let mut coeff = k.zero();
        for j in i.saturating_sub(dg)..=df.min(i) {
            coeff = k.add(&coeff, &k.mul(&f[j], &g[i - j]));
        }
        h.push(coeff);
    }
    dup_strip(h)
}

/// Which rows are zero. Most are where the degrees are high and the terms few.
fn zero_rows(rows: &[Dmp], v: usize) -> Vec<bool> {
    rows.iter().map(|row| dmp_zero_p(row, v)).collect()
}

/// Add `row` to a sum that may have no term yet.
fn add_row(sum: &mut Option<Dmp>, row: Dmp, v: usize, k: &Dom) {
    *sum = Some(match sum.take() {
        Some(sum) => dmp_add(&sum, &row, v, k),
        None => row,
    });
}

/// Count the `m*n` products of rows in a product in several variables: also a
/// zero row is looked at. True once the work is used up; the caller then
/// returns anything, which is not used.
fn rows_stopped(m: usize, n: usize) -> bool {
    charge_short(m, n);
    let stopped = bela_par::work::stop();
    if stopped {
        bela_par::work::leave_if_stopped();
    }
    stopped
}

/// `dmp_mul(f, g, u, K)`.
pub fn dmp_mul(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_mul(f.leaf(), g.leaf(), k));
    }
    if f == g {
        return dmp_sqr(f, u, k);
    }
    let df = dmp_degree(f, u);
    if df < 0 {
        return f.clone();
    }
    let dg = dmp_degree(g, u);
    if dg < 0 {
        return g.clone();
    }
    let (df, dg) = (df as usize, dg as usize);
    if rows_stopped(df + 1, dg + 1) {
        return f.clone();
    }
    let (fv, gv, v) = (f.node(), g.node(), u - 1);
    let (f_zeros, g_zeros) = (zero_rows(fv, v), zero_rows(gv, v));
    let mut h = Vec::with_capacity(df + dg + 1);
    for i in 0..=df + dg {
        let mut coeff: Option<Dmp> = None;
        for j in i.saturating_sub(dg)..=df.min(i) {
            if !f_zeros[j] && !g_zeros[i - j] {
                add_row(&mut coeff, dmp_mul(&fv[j], &gv[i - j], v, k), v, k);
            }
        }
        h.push(coeff.unwrap_or_else(|| dmp_zero(v)));
    }
    dmp_strip(Dmp::N(h), u)
}

/// `dup_sqr(f, K)`.
pub fn dup_sqr(f: &[Coef], k: &Dom) -> Vec<Coef> {
    if let Some(h) = zz_dup_mul(f, f, k) {
        return h;
    }
    if f.is_empty() {
        return vec![];
    }
    let df = f.len() - 1;
    let mut h = Vec::with_capacity(2 * df + 1);
    for i in 0..=2 * df {
        let mut c = k.zero();
        let jmin = i.saturating_sub(df);
        let jmax = i.min(df);
        let n = jmax - jmin + 1;
        let jmax2 = (jmin + n / 2) as i64 - 1;
        let mut j = jmin as i64;
        while j <= jmax2 {
            let jj = j as usize;
            c = k.add(&c, &k.mul(&f[jj], &f[i - jj]));
            j += 1;
        }
        c = k.add(&c, &c);
        if n & 1 == 1 {
            let elem = &f[(jmax2 + 1) as usize];
            c = k.add(&c, &k.mul(elem, elem));
        }
        h.push(c);
    }
    dup_strip(h)
}

/// `dmp_sqr(f, u, K)`.
pub fn dmp_sqr(f: &Dmp, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_sqr(f.leaf(), k));
    }
    let df = dmp_degree(f, u);
    if df < 0 {
        return f.clone();
    }
    let df = df as usize;
    if rows_stopped(df + 1, df / 2 + 1) {
        return f.clone();
    }
    let (fv, v) = (f.node(), u - 1);
    let two = k.from_int(2);
    let zeros = zero_rows(fv, v);
    let mut h = Vec::with_capacity(2 * df + 1);
    for i in 0..=2 * df {
        let mut c: Option<Dmp> = None;
        let jmin = i.saturating_sub(df);
        let jmax = i.min(df);
        let n = jmax - jmin + 1;
        let jmax2 = (jmin + n / 2) as i64 - 1;
        let mut j = jmin as i64;
        while j <= jmax2 {
            let jj = j as usize;
            if !zeros[jj] && !zeros[i - jj] {
                add_row(&mut c, dmp_mul(&fv[jj], &fv[i - jj], v, k), v, k);
            }
            j += 1;
        }
        c = c.map(|c| dmp_mul_ground(&c, &two, v, k));
        let middle = (jmax2 + 1) as usize;
        if n & 1 == 1 && !zeros[middle] {
            add_row(&mut c, dmp_sqr(&fv[middle], v, k), v, k);
        }
        h.push(c.unwrap_or_else(|| dmp_zero(v)));
    }
    dmp_strip(Dmp::N(h), u)
}

/// `dup_pow(f, n, K)`.
pub fn dup_pow(f: &[Coef], n: usize, k: &Dom) -> Vec<Coef> {
    if n == 0 {
        return vec![k.one()];
    }
    if n == 1 || f.is_empty() || (f.len() == 1 && k.is_one(&f[0])) {
        return f.to_vec();
    }
    let (mut f, mut n) = (f.to_vec(), n);
    let mut g = vec![k.one()];
    loop {
        let m = n;
        n /= 2;
        if m % 2 == 1 {
            g = dup_mul(&g, &f, k);
            if n == 0 {
                break;
            }
        }
        f = dup_sqr(&f, k);
    }
    g
}

/// `dmp_pow(f, n, u, K)`.
pub fn dmp_pow(f: &Dmp, n: usize, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_pow(f.leaf(), n, k));
    }
    if n == 0 {
        return dmp_one(u, k);
    }
    if n == 1 || dmp_zero_p(f, u) || dmp_one_p(f, u, k) {
        return f.clone();
    }
    let (mut f, mut n) = (f.clone(), n);
    let mut g = dmp_one(u, k);
    loop {
        let m = n;
        n /= 2;
        if m & 1 == 1 {
            g = dmp_mul(&g, &f, u, k);
            if n == 0 {
                break;
            }
        }
        f = dmp_sqr(&f, u, k);
    }
    g
}

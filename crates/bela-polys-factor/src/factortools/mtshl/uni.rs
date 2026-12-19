//! Dense univariate arithmetic in `Z_P[x_0]` (highest degree first), the
//! univariate diophantine solver and transposed Vandermonde systems.

use super::Fail;
use super::field::Field;
use super::poly::Dup;

pub(super) fn strip<F: Field>(k: &F, mut f: Dup<F::E>) -> Dup<F::E> {
    let i = f.iter().take_while(|c| k.is_zero(c)).count();
    if i > 0 {
        f.drain(..i);
    }
    f
}

/// The coefficient of `x**e`.
pub(super) fn coeff<F: Field>(k: &F, f: &[F::E], e: usize) -> F::E {
    if e < f.len() {
        f[f.len() - 1 - e].clone()
    } else {
        k.zero()
    }
}

fn mul<F: Field>(k: &F, f: &[F::E], g: &[F::E]) -> Dup<F::E> {
    if f.is_empty() || g.is_empty() {
        return vec![];
    }
    let mut h = vec![k.zero(); f.len() + g.len() - 1];
    for (i, a) in f.iter().enumerate() {
        if k.is_zero(a) {
            continue;
        }
        for (j, b) in g.iter().enumerate() {
            h[i + j] = k.mul_add(&h[i + j], a, b);
        }
    }
    h
}

/// Quotient and remainder; `ginv` is the inverse of `g`'s leading
/// coefficient.
fn divmod<F: Field>(k: &F, f: &[F::E], g: &[F::E], ginv: &F::E) -> (Dup<F::E>, Dup<F::E>) {
    let dg = g.len() - 1;
    if f.len() <= dg {
        return (vec![], f.to_vec());
    }
    let mut r = f.to_vec();
    let mut q = Vec::with_capacity(f.len() - dg);
    for i in 0..f.len() - dg {
        let c = k.mul(&r[i], ginv);
        if !k.is_zero(&c) {
            let nc = k.neg(&c);
            for t in 1..=dg {
                r[i + t] = k.mul_add(&r[i + t], &nc, &g[t]);
            }
        }
        q.push(c);
    }
    let r = r.split_off(f.len() - dg);
    (q, strip(k, r))
}

fn rem<F: Field>(k: &F, f: &[F::E], g: &[F::E], ginv: &F::E) -> Dup<F::E> {
    divmod(k, f, g, ginv).1
}

fn sub<F: Field>(k: &F, f: &[F::E], g: &[F::E]) -> Dup<F::E> {
    let n = f.len().max(g.len());
    let at = |h: &[F::E], i: usize| {
        let off = n - h.len();
        if i >= off {
            h[i - off].clone()
        } else {
            k.zero()
        }
    };
    strip(k, (0..n).map(|i| k.sub(&at(f, i), &at(g, i))).collect())
}

/// The inverse of `a` modulo `f`, or `Unlucky` if they aren't coprime.
fn invmod<F: Field>(k: &F, a: &[F::E], f: &[F::E]) -> Result<Dup<F::E>, Fail> {
    let finv = k.inv(&f[0]);
    let (mut r0, mut r1) = (f.to_vec(), rem(k, a, f, &finv));
    let (mut s0, mut s1): (Dup<F::E>, Dup<F::E>) = (vec![], vec![k.one()]);
    while !r1.is_empty() {
        let (q, r) = divmod(k, &r0, &r1, &k.inv(&r1[0]));
        r0 = std::mem::replace(&mut r1, r);
        let s = sub(k, &s0, &mul(k, &q, &s1));
        s0 = std::mem::replace(&mut s1, s);
    }
    if r0.len() != 1 {
        return Err(Fail::Unlucky);
    }
    let inv = k.inv(&r0[0]);
    Ok(s0.iter().map(|c| k.mul(c, &inv)).collect())
}

/// For univariate `F_i`, the `w_i` with `w_i * prod(F_l, l != i) = 1
/// (mod F_i)`, and the inverses of the leading coefficients of the `F_i`.
pub(super) struct Inverses<E> {
    w: Vec<Dup<E>>,
    finv: Vec<E>,
}

pub(super) fn inverses<F: Field>(k: &F, fs: &[Dup<F::E>]) -> Result<Inverses<F::E>, Fail> {
    let finv: Vec<F::E> = fs.iter().map(|f| k.inv(&f[0])).collect();
    let mut w = Vec::with_capacity(fs.len());
    for (i, f) in fs.iter().enumerate() {
        let mut g = vec![k.one()];
        for (l, h) in fs.iter().enumerate() {
            if l != i {
                g = rem(k, &mul(k, &g, h), f, &finv[i]);
            }
        }
        w.push(invmod(k, &g, f)?);
    }
    Ok(Inverses { w, finv })
}

/// The unique solution of `sum(s_i * prod(F_l, l != i)) = c` in `Z_P[x_0]`
/// with `deg s_i < deg F_i` (`deg c < sum(deg F_i)`; Chinese remainders).
pub(super) fn solve<F: Field>(
    k: &F,
    fs: &[Dup<F::E>],
    inv: &Inverses<F::E>,
    c: &[F::E],
) -> Vec<Dup<F::E>> {
    fs.iter()
        .zip(&inv.w)
        .zip(&inv.finv)
        .map(|((f, w), fi)| rem(k, &mul(k, &rem(k, c, f, fi), w), f, fi))
        .collect()
}

/// Solve the transposed Vandermonde system `sum(c_l * m_l**n) = v_n` for
/// `n = 1 ..= t` in `O(t**2)` (Zippel 1990; Step 15 of Algorithm 4 of
/// Monagan and Tuncer 2020).
pub(super) fn vandermonde<F: Field>(k: &F, ms: &[F::E], vs: &[F::E]) -> Result<Vec<F::E>, Fail> {
    let t = ms.len();
    // the master polynomial prod(z - m_l), low degree first
    let mut master = vec![k.one()];
    for m in ms {
        let mut next = vec![k.zero(); master.len() + 1];
        for (i, a) in master.iter().enumerate() {
            next[i + 1] = k.add(&next[i + 1], a);
            next[i] = k.sub(&next[i], &k.mul(a, m));
        }
        master = next;
    }
    let mut cs = Vec::with_capacity(t);
    let mut q = vec![k.zero(); t];
    for m in ms {
        // q = master/(z - m) by synthetic division, low degree first
        let mut acc = k.zero();
        for i in (1..=t).rev() {
            acc = k.mul_add(&master[i], &acc, m);
            q[i - 1] = acc.clone();
        }
        let num = q
            .iter()
            .zip(vs)
            .fold(k.zero(), |s, (qi, vi)| k.mul_add(&s, qi, vi));
        let mut den = k.zero();
        for qi in q.iter().rev() {
            den = k.mul_add(qi, &den, m);
        }
        let den = k.mul(&den, m);
        if k.is_zero(&den) {
            return Err(Fail::Unlucky);
        }
        cs.push(k.mul(&num, &k.inv(&den)));
    }
    Ok(cs)
}

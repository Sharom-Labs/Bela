//! Sparse polynomials over `Z_P` with packed monomials: the exponent of
//! `x_i` occupies bits `i*bits .. (i+1)*bits` of a `u128`, so multiplying
//! monomials is adding integers. Field widths leave room for every product
//! the lifting forms, so exponents never carry into a neighbour.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use super::field::{Field, Rng};

pub(super) type Mono = u128;

/// A multiplicative hash (FxHash); monomials are already well-mixed
/// integers and the maps never see adversarial keys.
#[derive(Default, Clone, Copy)]
pub(super) struct FxHasher(u64);

impl Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn write_u128(&mut self, i: u128) {
        self.write_u64(i as u64);
        self.write_u64((i >> 64) as u64);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }
}

pub(super) type Fx = BuildHasherDefault<FxHasher>;
pub(super) type Map<K, V> = HashMap<K, V, Fx>;

/// A sparse polynomial: nonzero coefficients by packed monomial.
pub(super) type Sp<E> = Map<Mono, E>;

/// A dense univariate polynomial in `x_0`, highest degree first, without
/// leading zeros.
pub(super) type Dup<E> = Vec<E>;

/// Tables of powers of a point's coordinates, one row per variable.
pub(super) type Tables<E> = Vec<Vec<E>>;

/// The shared data of one lifting: the field, monomial packing, degree
/// bounds (those of `f`) and the random number generator.
pub(super) struct Ctx<F: Field> {
    pub(super) k: F,
    pub(super) nvars: usize,
    pub(super) bits: u32,
    pub(super) mask: Mono,
    pub(super) bounds: Vec<usize>,
    pub(super) rng: Rng,
}

impl<F: Field> Ctx<F> {
    pub(super) fn pack(&self, exps: &[usize]) -> Mono {
        let mut m = 0;
        for (i, &e) in exps.iter().enumerate() {
            m |= (e as Mono) << (i as u32 * self.bits);
        }
        m
    }

    pub(super) fn unpack(&self, m: Mono) -> Vec<usize> {
        (0..self.nvars).map(|i| self.degree(m, i)).collect()
    }

    #[inline]
    pub(super) fn degree(&self, m: Mono, i: usize) -> usize {
        ((m >> (i as u32 * self.bits)) & self.mask) as usize
    }

    #[inline]
    pub(super) fn deg0(&self, m: Mono) -> usize {
        (m & self.mask) as usize
    }

    pub(super) fn var(&self, i: usize, e: usize) -> Mono {
        (e as Mono) << (i as u32 * self.bits)
    }

    pub(super) fn nonzero(&self) -> F::E {
        self.k.random_nonzero(&self.rng)
    }

    pub(super) fn random_point(&self, n: usize) -> Vec<F::E> {
        (0..n).map(|_| self.nonzero()).collect()
    }

    // -- arithmetic ---------------------------------------------------------------------

    fn accumulate(&self, h: &mut Sp<F::E>, m: Mono, c: F::E) {
        let k = &self.k;
        match h.entry(m) {
            std::collections::hash_map::Entry::Occupied(mut o) => {
                let s = k.add(o.get(), &c);
                if k.is_zero(&s) {
                    o.remove();
                } else {
                    *o.get_mut() = s;
                }
            }
            std::collections::hash_map::Entry::Vacant(v) => {
                if !k.is_zero(&c) {
                    v.insert(c);
                }
            }
        }
    }

    pub(super) fn add_assign(&self, h: &mut Sp<F::E>, g: &Sp<F::E>) {
        for (&m, c) in g {
            self.accumulate(h, m, c.clone());
        }
    }

    pub(super) fn sub(&self, f: &Sp<F::E>, g: &Sp<F::E>) -> Sp<F::E> {
        let mut h = f.clone();
        for (&m, c) in g {
            self.accumulate(&mut h, m, self.k.neg(c));
        }
        h
    }

    /// `h += f*g`.
    pub(super) fn add_mul_assign(&self, h: &mut Sp<F::E>, f: &Sp<F::E>, g: &Sp<F::E>) {
        let k = &self.k;
        let (f, g) = if f.len() > g.len() { (g, f) } else { (f, g) };
        let g: Vec<(Mono, &F::E)> = g.iter().map(|(&m, c)| (m, c)).collect();
        for (&ma, ca) in f {
            for &(mb, cb) in &g {
                let e = h.entry(ma + mb).or_insert_with(|| k.zero());
                *e = k.mul_add(e, ca, cb);
            }
        }
        h.retain(|_, c| !k.is_zero(c));
    }

    pub(super) fn mul(&self, f: &Sp<F::E>, g: &Sp<F::E>) -> Sp<F::E> {
        let mut h = Sp::default();
        self.add_mul_assign(&mut h, f, g);
        h
    }

    pub(super) fn scale(&self, f: &Sp<F::E>, a: &F::E) -> Sp<F::E> {
        let k = &self.k;
        f.iter()
            .map(|(&m, c)| (m, k.mul(c, a)))
            .filter(|(_, c)| !k.is_zero(c))
            .collect()
    }

    /// Multiply by the monomial `m0`.
    pub(super) fn shift(&self, f: &Sp<F::E>, m0: Mono) -> Sp<F::E> {
        f.iter().map(|(&m, c)| (m + m0, c.clone())).collect()
    }

    pub(super) fn degree_in(&self, f: &Sp<F::E>, i: usize) -> i64 {
        f.keys()
            .map(|&m| self.degree(m, i) as i64)
            .max()
            .unwrap_or(-1)
    }

    /// Powers `a**0 ..= a**n`.
    pub(super) fn powers(&self, a: &F::E, n: usize) -> Vec<F::E> {
        let k = &self.k;
        let mut pw = Vec::with_capacity(n + 1);
        pw.push(k.one());
        for i in 0..n {
            pw.push(k.mul(&pw[i], a));
        }
        pw
    }

    /// Substitute `x_i = a`.
    pub(super) fn eval_var(&self, f: &Sp<F::E>, i: usize, a: &F::E) -> Sp<F::E> {
        let k = &self.k;
        let pw = self.powers(a, self.degree_in(f, i).max(0) as usize);
        let mut h: Sp<F::E> = Sp::default();
        for (&m, c) in f {
            let e = self.degree(m, i);
            let m = m - self.var(i, e);
            let v = h.entry(m).or_insert_with(|| k.zero());
            *v = k.mul_add(v, c, &pw[e]);
        }
        h.retain(|_, c| !k.is_zero(c));
        h
    }

    /// Rows `0 ..= n` of Pascal's triangle in `Z_P`.
    fn binomials(&self, n: usize) -> Vec<Vec<F::E>> {
        let k = &self.k;
        let mut rows: Vec<Vec<F::E>> = vec![vec![k.one()]];
        for i in 1..=n {
            let prev = &rows[i - 1];
            let mut row = vec![k.one()];
            for t in 1..i {
                row.push(k.add(&prev[t - 1], &prev[t]));
            }
            row.push(k.one());
            rows.push(row);
        }
        rows
    }

    /// The Taylor coefficients of `f` in `x_i - a`, free of `x_i`.
    pub(super) fn taylor(&self, f: &Sp<F::E>, i: usize, a: &F::E) -> Vec<Sp<F::E>> {
        let k = &self.k;
        let n = self.degree_in(f, i);
        if n < 0 {
            return vec![];
        }
        let n = n as usize;
        let binom = self.binomials(n);
        let pw = self.powers(a, n);
        let mut t: Vec<Sp<F::E>> = vec![Sp::default(); n + 1];
        for (&m, c) in f {
            let e = self.degree(m, i);
            let m = m - self.var(i, e);
            let row = &binom[e];
            for (kk, tk) in t.iter_mut().enumerate().take(e + 1) {
                let b = k.mul(&row[kk], &pw[e - kk]);
                let v = tk.entry(m).or_insert_with(|| k.zero());
                *v = k.mul_add(v, c, &b);
            }
        }
        for tk in &mut t {
            tk.retain(|_, c| !k.is_zero(c));
        }
        t
    }

    /// The inverse of [`Ctx::taylor`]: `sum(T[k]*(x_i - a)**k)`.
    pub(super) fn untaylor(&self, t: &[Sp<F::E>], i: usize, a: &F::E) -> Sp<F::E> {
        let k = &self.k;
        let n = t.len().saturating_sub(1);
        let binom = self.binomials(n);
        let pw = self.powers(&k.neg(a), n);
        let mut h: Sp<F::E> = Sp::default();
        for (kk, tk) in t.iter().enumerate() {
            for (tt, bin) in binom[kk].iter().enumerate() {
                let b = k.mul(bin, &pw[kk - tt]);
                if k.is_zero(&b) {
                    continue;
                }
                let e = self.var(i, tt);
                for (&m, c) in tk {
                    let v = h.entry(m + e).or_insert_with(|| k.zero());
                    *v = k.mul_add(v, c, &b);
                }
            }
        }
        h.retain(|_, c| !k.is_zero(c));
        h
    }

    // -- evaluation at points -------------------------------------------------------------

    /// Tables of powers of `point[v]` up to the degree bound of `x_v`.
    pub(super) fn power_tables(&self, point: &[F::E]) -> Tables<F::E> {
        point
            .iter()
            .enumerate()
            .map(|(v, b)| self.powers(b, self.bounds[v].max(1)))
            .collect()
    }

    /// Power tables of the `n`-th power of the point of `tables`.
    pub(super) fn powered(&self, tables: &Tables<F::E>, n: u64) -> Tables<F::E> {
        let k = &self.k;
        tables
            .iter()
            .map(|row| {
                let b = row.get(1).cloned().unwrap_or_else(|| k.one());
                self.powers(&k.pow(&b, n), row.len() - 1)
            })
            .collect()
    }

    /// The value of the monomial `m` in the variables `first .. nvars`.
    pub(super) fn monomial_value(
        &self,
        m: Mono,
        tables: &Tables<F::E>,
        first: usize,
        nvars: usize,
    ) -> F::E {
        let k = &self.k;
        let mut val = k.one();
        for (v, row) in tables.iter().enumerate().take(nvars).skip(first) {
            let e = self.degree(m, v);
            if e != 0 {
                let p = match row.get(e) {
                    Some(p) => p.clone(),
                    None => k.pow(&row[1], e as u64),
                };
                val = k.mul(&val, &p);
            }
        }
        val
    }

    /// Evaluate `f` at a point in all of its variables.
    pub(super) fn eval_point(&self, f: &Sp<F::E>, tables: &Tables<F::E>, nvars: usize) -> F::E {
        let k = &self.k;
        f.iter().fold(k.zero(), |acc, (&m, c)| {
            k.mul_add(&acc, c, &self.monomial_value(m, tables, 0, nvars))
        })
    }

    /// Evaluate the variables `x_1, ...` of `f`, giving a dense univariate
    /// polynomial in `x_0`.
    pub(super) fn eval_x0(&self, f: &Sp<F::E>, tables: &Tables<F::E>, nvars: usize) -> Dup<F::E> {
        let k = &self.k;
        let n = f.keys().map(|&m| self.deg0(m)).max();
        let Some(n) = n else {
            return vec![];
        };
        let mut out = vec![k.zero(); n + 1];
        for (&m, c) in f {
            let e = self.deg0(m);
            let v = &mut out[n - e];
            *v = k.mul_add(v, c, &self.monomial_value(m, tables, 1, nvars));
        }
        super::uni::strip(k, out)
    }

    /// Univariate images of `f` at the powers `1 ..= s` of the point of
    /// `tables`, updating one array of term values (Section 2.4 of Monagan
    /// and Tuncer 2020).
    pub(super) fn images_of(
        &self,
        f: &Sp<F::E>,
        tables: &Tables<F::E>,
        s: usize,
        m: usize,
    ) -> Vec<Dup<F::E>> {
        let k = &self.k;
        let n = f.keys().map(|&mo| self.deg0(mo)).max().unwrap_or(0);
        let mut es = vec![];
        let mut cs = vec![];
        let mut ths = vec![];
        for (&mo, c) in f {
            es.push(self.deg0(mo));
            cs.push(c.clone());
            ths.push(self.monomial_value(mo, tables, 1, m));
        }
        let mut imgs = Vec::with_capacity(s);
        for _ in 0..s {
            let mut acc = vec![k.zero(); n + 1];
            for t in 0..cs.len() {
                cs[t] = k.mul(&cs[t], &ths[t]);
                let v = &mut acc[n - es[t]];
                *v = k.add(v, &cs[t]);
            }
            imgs.push(super::uni::strip(k, acc));
        }
        imgs
    }

    pub(super) fn sp_from_dup(&self, f: &[F::E]) -> Sp<F::E> {
        let n = f.len().saturating_sub(1);
        f.iter()
            .enumerate()
            .filter(|(_, c)| !self.k.is_zero(c))
            .map(|(i, c)| ((n - i) as Mono, c.clone()))
            .collect()
    }
}

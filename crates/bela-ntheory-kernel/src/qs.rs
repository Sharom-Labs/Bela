//! `sympy.ntheory.qs`: the self-initializing quadratic sieve, step for step
//! as SymPy runs it (same random polynomial choice, same relations).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::NResult;
use crate::factor::{Factors, perfect_power_max};
use crate::primetest::isprime;
use crate::residue::sqrt_mod_prime_power;
use crate::rng::PyRandom;
use crate::util::PowMod as _;
use crate::util::{big, bit_scan1, invert, isqrt, ln};

/// `a*x**2 + 2*a*b*x + b**2 - N` and `a*x + b`.
#[derive(Clone, Debug)]
pub struct SievePolynomial {
    pub a: BigInt,
    pub b: BigInt,
    a2: BigInt,
    ab: BigInt,
    b2: BigInt,
}

impl SievePolynomial {
    pub fn new(a: BigInt, b: BigInt, n: &BigInt) -> SievePolynomial {
        let a2 = &a * &a;
        let ab = 2 * &a * &b;
        let b2 = &b * &b - n;
        SievePolynomial { a, b, a2, ab, b2 }
    }
    pub fn eval_u(&self, x: i64) -> BigInt {
        &self.a * x + &self.b
    }
    pub fn eval_v(&self, x: i64) -> BigInt {
        (&self.a2 * x + &self.ab) * x + &self.b2
    }
}

/// A factor base prime with its square root of `N` and sieve data.
#[derive(Clone, Debug)]
pub struct FactorBaseElem {
    pub prime: u64,
    pub tmem_p: u64,
    pub log_p: i64,
    pub soln1: Option<u64>,
    pub soln2: Option<u64>,
    pub b_ainv: Vec<u64>,
}

/// `_generate_factor_base(prime_bound, n)`.
pub fn generate_factor_base(
    prime_bound: u64,
    n: &BigInt,
) -> (Option<usize>, Option<usize>, Vec<FactorBaseElem>) {
    let mut fb: Vec<FactorBaseElem> = vec![];
    let (mut idx_1000, mut idx_5000) = (None, None);
    for prime in crate::generate::global::sieve_primes(1, prime_bound) {
        let pb = BigInt::from(prime);
        if n.pow_mod(&BigInt::from((prime - 1) / 2), &pb).is_one() {
            if prime > 1000 && idx_1000.is_none() {
                idx_1000 = Some(fb.len().saturating_sub(1));
            }
            if prime > 5000 && idx_5000.is_none() {
                idx_5000 = Some(fb.len().saturating_sub(1));
            }
            let residue = sqrt_mod_prime_power(n, &pb, 1)
                .and_then(|r| r[0].to_u64())
                .unwrap_or(0);
            let log_p = ((prime as f64).ln() * 1024.0).round_ties_even() as i64;
            fb.push(FactorBaseElem {
                prime,
                tmem_p: residue,
                log_p,
                soln1: None,
                soln2: None,
                b_ainv: vec![],
            });
        }
    }
    (idx_1000, idx_5000, fb)
}

/// `randint(a, b)`: the random source of `_generate_polynomial`.
pub type RandInt<'a> = Box<dyn FnMut(i64, i64) -> i64 + 'a>;

/// The polynomials of `_generate_polynomial`, one after another.
pub struct PolyGen<'a> {
    n: BigInt,
    m: u64,
    start: usize,
    end: usize,
    rng: RandInt<'a>,
    g: Option<SievePolynomial>,
    bs: Vec<BigInt>,
    i: u64,
}

impl<'a> PolyGen<'a> {
    pub fn new(
        n: &BigInt,
        m: u64,
        fb_len: usize,
        idx_1000: Option<usize>,
        idx_5000: Option<usize>,
        rng: RandInt<'a>,
    ) -> PolyGen<'a> {
        // `idx or default`: index 0 counts as unset.
        let start = idx_1000.filter(|&i| i != 0).unwrap_or(0);
        let end = idx_5000.filter(|&i| i != 0).unwrap_or(fb_len - 1);
        PolyGen {
            n: n.clone(),
            m,
            start,
            end,
            rng,
            g: None,
            bs: vec![],
            i: 0,
        }
    }

    fn fresh(&mut self, fb: &mut [FactorBaseElem]) -> SievePolynomial {
        let approx_val = ln(&(2 * &self.n)) / 2.0 - (self.m as f64).ln();
        let (mut best_a, mut best_q, mut best_ratio): (BigInt, Vec<usize>, Option<f64>) =
            (BigInt::zero(), vec![], None);
        for _ in 0..50 {
            let mut a = BigInt::one();
            let mut q: Vec<usize> = vec![];
            while ln(&a) < approx_val {
                let mut rand_p = 0usize;
                while rand_p == 0 || q.contains(&rand_p) {
                    rand_p = (self.rng)(self.start as i64, self.end as i64) as usize;
                }
                a *= fb[rand_p].prime;
                q.push(rand_p);
            }
            let ratio = (ln(&a) - approx_val).exp();
            if best_ratio.is_none_or(|b| (ratio - 1.0).abs() < (b - 1.0).abs()) {
                best_q = q;
                best_a = a;
                best_ratio = Some(ratio);
            }
        }
        let a = best_a;
        let mut bs = vec![];
        for &val in &best_q {
            let q_l = BigInt::from(fb[val].prime);
            let inv = invert(&(&a / &q_l), &q_l).unwrap_or_default();
            let mut gamma = (BigInt::from(fb[val].tmem_p) * inv).mod_floor(&q_l);
            if 2 * &gamma > q_l {
                gamma = &q_l - gamma;
            }
            bs.push(&a / &q_l * gamma);
        }
        let b: BigInt = bs.iter().sum();
        let g = SievePolynomial::new(a.clone(), b.clone(), &self.n);
        for f in fb.iter_mut() {
            let p = BigInt::from(f.prime);
            if (&a % &p).is_zero() {
                f.soln1 = None;
                continue;
            }
            let a_inv = invert(&a, &p).unwrap_or_default();
            f.b_ainv = bs
                .iter()
                .map(|be| ((BigInt::from(2) * be * &a_inv) % &p).to_u64().unwrap_or(0))
                .collect();
            let t = BigInt::from(f.tmem_p);
            f.soln1 = (&a_inv * (&t - &b)).mod_floor(&p).to_u64();
            f.soln2 = (&a_inv * (-&t - &b)).mod_floor(&p).to_u64();
        }
        self.bs = bs;
        g
    }

    /// The next polynomial; updates the solutions in the factor base.
    pub fn next(&mut self, fb: &mut [FactorBaseElem]) -> SievePolynomial {
        let k = self.bs.len() as u32;
        if self.g.is_none() || self.i + 1 >= 1u64 << k.saturating_sub(1) {
            let g = self.fresh(fb);
            self.g = Some(g.clone());
            self.i = 0;
            return g;
        }
        self.i += 1;
        let i = self.i;
        let v = i.trailing_zeros() as usize;
        let neg_pow: i64 = 2 * ((i >> (v + 1)) % 2) as i64 - 1;
        let g = self.g.as_ref().expect("set");
        let b = &g.b + 2 * neg_pow * &self.bs[v];
        let g = SievePolynomial::new(g.a.clone(), b, &self.n);
        for f in fb.iter_mut() {
            let Some(s1) = f.soln1 else {
                continue;
            };
            let p = f.prime as i128;
            let d = neg_pow as i128 * f.b_ainv[v] as i128;
            f.soln1 = Some((s1 as i128 - d).rem_euclid(p) as u64);
            f.soln2 = f.soln2.map(|s2| (s2 as i128 - d).rem_euclid(p) as u64);
        }
        self.g = Some(g.clone());
        g
    }
}

/// `_gen_sieve_array(M, factor_base)`.
pub fn gen_sieve_array(m: u64, fb: &[FactorBaseElem]) -> Vec<i64> {
    let len = (2 * m + 1) as usize;
    let mut arr = vec![0i64; len];
    for f in fb {
        let Some(s1) = f.soln1 else {
            continue;
        };
        let p = f.prime as usize;
        let mut idx = ((m + s1) % f.prime) as usize;
        while idx < 2 * m as usize {
            arr[idx] += f.log_p;
            idx += p;
        }
        if f.prime == 2 {
            continue;
        }
        let mut idx = ((m + f.soln2.unwrap_or(0)) % f.prime) as usize;
        while idx < 2 * m as usize {
            arr[idx] += f.log_p;
            idx += p;
        }
    }
    arr
}

/// `_check_smoothness(num, factor_base)`: `(exponent parity vector, rest)`.
/// Zero has no finite prime-exponent vector: leave residual zero so it is
/// neither a smooth relation (residual one) nor a partial prime relation.
pub fn check_smoothness(num: &BigInt, fb: &[FactorBaseElem]) -> (BigInt, BigInt) {
    if num.is_zero() {
        return (BigInt::zero(), BigInt::zero());
    }
    let mut vec = BigInt::zero();
    if num.is_negative() {
        vec = BigInt::one();
    }
    if let Some(mut rest) = num.magnitude().to_u128() {
        // The same divisions in machine integers: the trial division of
        // every candidate by every factor base prime dominated `qs`.
        for (i, f) in fb.iter().enumerate() {
            let p = u128::from(f.prime);
            if rest % p != 0 {
                continue;
            }
            let mut e = 1u32;
            rest /= p;
            while rest % p == 0 {
                e += 1;
                rest /= p;
            }
            if e % 2 == 1 {
                vec += BigInt::one() << (i + 1);
            }
        }
        return (vec, BigInt::from(rest));
    }
    let mut num = num.abs();
    for (i, f) in fb.iter().enumerate() {
        let p = BigInt::from(f.prime);
        if !(&num % &p).is_zero() {
            continue;
        }
        let mut e = 1u32;
        num /= &p;
        while (&num % &p).is_zero() {
            e += 1;
            num /= &p;
        }
        if e % 2 == 1 {
            vec += BigInt::one() << (i + 1);
        }
    }
    (vec, num)
}

pub type Relation = (BigInt, BigInt, BigInt);

/// `_trial_division_stage(...)`: `(smooth relations, proper factors)`.
#[allow(clippy::too_many_arguments)]
pub fn trial_division_stage(
    n: &BigInt,
    m: u64,
    fb: &[FactorBaseElem],
    sieve_array: &[i64],
    poly: &SievePolynomial,
    partial: &mut Vec<(BigInt, Relation)>,
    error_term: f64,
) -> (Vec<Relation>, Vec<BigInt>) {
    let accumulated = ((m as f64).ln() + ln(n) / 2.0 - error_term) * 1024.0;
    let mut smooth = vec![];
    let mut proper: Vec<BigInt> = vec![];
    let bound = BigInt::from(128 * fb.last().map_or(0, |f| f.prime));
    for (k, &val) in sieve_array.iter().enumerate() {
        if (val as f64) < accumulated {
            continue;
        }
        let x = k as i64 - m as i64;
        let v = poly.eval_v(x);
        let (vec, num) = check_smoothness(&v, fb);
        if num.is_one() {
            smooth.push((poly.eval_u(x), v, vec));
        } else if num < bound && isprime(&num) {
            if (n % &num).is_zero() {
                if !proper.contains(&num) {
                    proper.push(num);
                }
                continue;
            }
            let u = poly.eval_u(x);
            if let Some(pos) = partial.iter().position(|e| e.0 == num) {
                let (_, (u_prev, v_prev, vec_prev)) = partial.remove(pos);
                let inv = invert(&num, n).unwrap_or_default();
                let u = (u * u_prev * inv).mod_floor(n);
                let v = v * v_prev / (&num * &num);
                smooth.push((u, v, vec ^ vec_prev));
            } else {
                partial.push((num, (u, v, vec)));
            }
        }
    }
    (smooth, proper)
}

/// `_find_factor(N, smooth_relations, col)`: the proper factors found from
/// the dependencies, in SymPy's order.
pub fn find_factor(n: &BigInt, rels: &[Relation], col: usize) -> Vec<BigInt> {
    if rels.iter().any(|r| r.2.is_negative()) {
        // Python's infinite two's complement: only reachable from a caller's
        // own relations, never the sieve's.
        return find_factor_signed(n, rels, col);
    }
    // The same elimination on fixed-width bit rows: a row operation per
    // word instead of a fresh BigInt per bit test (seconds for a factor base
    // of thousands of primes).
    let bits = rels.iter().map(|r| r.2.bits()).max().unwrap_or(0);
    let words = (bits.max(col as u64) as usize).div_ceil(64);
    // One contiguous row-major matrix of `words`-word rows.
    let mut matrix = vec![0u64; rels.len() * words];
    for (r, row) in rels.iter().zip(matrix.chunks_exact_mut(words.max(1))) {
        for (w, d) in row.iter_mut().zip(r.2.magnitude().iter_u64_digits()) {
            *w = d;
        }
    }
    let row = rels.len();
    // A marked row is its pivot column's bit alone from then on (a later
    // pivot's column is never set in it): record the column.
    let mut pivot_of: Vec<Option<usize>> = vec![None; row];
    let mut add_col = vec![0u64; words];
    for pos in 0..col {
        let (word, bit) = (pos / 64, 1u64 << (pos % 64));
        if let Some(i) = (0..row).find(|&i| matrix[i * words + word] & bit != 0) {
            // add_col = p ^ matrix[i]: the row without this column.
            let pivot_row = &mut matrix[i * words..(i + 1) * words];
            add_col.copy_from_slice(pivot_row);
            add_col[word] ^= bit;
            pivot_row.fill(0);
            pivot_row[word] = bit;
            pivot_of[i] = Some(pos);
            for mj in matrix[(i + 1) * words..].chunks_exact_mut(words) {
                if mj[word] & bit != 0 {
                    for (a, b) in mj.iter_mut().zip(&add_col) {
                        *a ^= b;
                    }
                }
            }
        }
    }
    let mut out = vec![];
    for i in 0..row {
        if pivot_of[i].is_some() {
            continue;
        }
        let mi = &matrix[i * words..(i + 1) * words];
        let (mut u, mut v) = (rels[i].0.clone(), rels[i].1.clone());
        for j in 0..row {
            if let Some(pos) = pivot_of[j]
                && mi[pos / 64] & (1u64 << (pos % 64)) != 0
            {
                u *= &rels[j].0;
                v *= &rels[j].1;
            }
        }
        let v = isqrt(&v.abs());
        let g = (u - v).gcd(n);
        if BigInt::one() < g && g < *n {
            out.push(g);
        }
    }
    out
}

/// `find_factor` for relations with negative (two's complement) rows.
fn find_factor_signed(n: &BigInt, rels: &[Relation], col: usize) -> Vec<BigInt> {
    let mut matrix: Vec<BigInt> = rels.iter().map(|r| r.2.clone()).collect();
    let row = matrix.len();
    let mut mark = vec![false; row];
    for pos in 0..col {
        let m = BigInt::one() << pos;
        for i in 0..row {
            let p = &matrix[i] & &m;
            if !p.is_zero() {
                let add_col = &p ^ &matrix[i];
                matrix[i] = m.clone();
                mark[i] = true;
                for mj in matrix.iter_mut().skip(i + 1) {
                    if !(&*mj & &m).is_zero() {
                        *mj = &*mj ^ &add_col;
                    }
                }
                break;
            }
        }
    }
    let mut out = vec![];
    for i in 0..row {
        if mark[i] {
            continue;
        }
        let (mut u, mut v) = (rels[i].0.clone(), rels[i].1.clone());
        for j in 0..row {
            if mark[j] && !(&matrix[i] & &matrix[j]).is_zero() {
                u *= &rels[j].0;
                v *= &rels[j].1;
            }
        }
        let v = isqrt(&v.abs());
        let g = (u - v).gcd(n);
        if BigInt::one() < g && g < *n {
            out.push(g);
        }
    }
    out
}

/// `qs_factor`'s error for a sieve interval Python can't index.
pub const QS_OVERFLOW: &str = "\u{0}OverflowError: cannot fit 'int' into an index-sized integer";
/// `qs_factor`'s error for a sieve array beyond memory.
pub const QS_MEMORY: &str = "\u{0}MemoryError";
/// The largest sieve array allocated (2^32 entries, 32 GiB).
const QS_SIEVE_LIMIT: u64 = 1 << 32;

/// `qs_factor(N, prime_bound, M, ERROR_TERM, seed)`.
pub fn qs_factor(
    n: &BigInt,
    prime_bound: u64,
    m: i64,
    error_term: f64,
    seed: &BigInt,
) -> NResult<Factors> {
    if *n < big(2) {
        return Err("N should be greater than 1".into());
    }
    let mut factors = Factors::default();
    let mut n = n.clone();
    if n.is_even() {
        let e = bit_scan1(&n);
        n >>= e;
        factors.set(big(2), e);
    }
    if isprime(&n) {
        factors.set(n, 1);
        return Ok(factors);
    }
    if let Some((b, e)) = perfect_power_max(&n, 3) {
        factors.set(b, e);
        return Ok(factors);
    }
    let mut n_copy = n.clone();
    let mut rng = PyRandom::new(seed);
    let (idx_1000, idx_5000, mut fb) = generate_factor_base(prime_bound, &n);
    let threshold = fb.len() * 105 / 100;
    // `_generate_polynomial` starts with `log(M)`.
    if m <= 0 {
        return Err("expected a positive input".into());
    }
    let m = m as u64;
    let mut smooth: Vec<Relation> = vec![];
    let mut partial: Vec<(BigInt, Relation)> = vec![];
    let fb_len = fb.len();
    // An empty factor base leaves `randint(0, len(factor_base) - 1)` an
    // empty range, once `a = 1` is still below the target size.
    if fb_len == 0 && ln(&(2 * &n)) / 2.0 - (m as f64).ln() > 0.0 {
        return Err("empty range in randint(0, -1)".into());
    }
    let mut polys = PolyGen::new(
        &n,
        m,
        fb_len,
        idx_1000,
        idx_5000,
        Box::new(|a, b| rng.randint_i64(a, b)),
    );
    let divide_out = |p: &BigInt, n_copy: &mut BigInt, factors: &mut Factors| {
        if !(&*n_copy % p).is_zero() {
            return;
        }
        let mut e = 1;
        *n_copy /= p;
        while (&*n_copy % p).is_zero() {
            *n_copy /= p;
            e += 1;
        }
        factors.set(p.clone(), e);
    };
    loop {
        let g = polys.next(&mut fb);
        // `[0]*(2*M + 1)`: past `sys.maxsize` Python can't index it, and an
        // array beyond memory is a MemoryError (not an allocation abort).
        if 2 * m + 1 > i64::MAX as u64 {
            return Err(QS_OVERFLOW.into());
        }
        if 2 * m + 1 > QS_SIEVE_LIMIT {
            return Err(QS_MEMORY.into());
        }
        let arr = gen_sieve_array(m, &fb);
        let (s_rel, p_f) = trial_division_stage(&n, m, &fb, &arr, &g, &mut partial, error_term);
        smooth.extend(s_rel);
        for p in p_f {
            divide_out(&p, &mut n_copy, &mut factors);
        }
        if threshold <= smooth.len() {
            break;
        }
    }
    for f in find_factor(&n, &smooth, fb_len + 1) {
        if (&n_copy % &f).is_zero() {
            divide_out(&f, &mut n_copy, &mut factors);
            if n_copy.is_one() || isprime(&n_copy) {
                break;
            }
        }
    }
    if !n_copy.is_one() {
        factors.set(n_copy, 1);
    }
    Ok(factors)
}

#[cfg(test)]
#[path = "qs/tests.rs"]
mod tests;

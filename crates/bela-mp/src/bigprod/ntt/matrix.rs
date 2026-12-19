//! Exact matrix squaring of univariate polynomials (with a caller-supplied
//! Kronecker layout for multivariate powers). Sharing a transform across
//! every occurrence of a matrix entry is substantially cheaper than doing
//! one integer convolution for every term of every dot product.
use super::{PRIMES, Prime, cached_tables, forward, inverse, mul_shoup, tables};
use num_bigint::{BigInt, Sign};

/// An indexed coefficient in Z or Z[i]. The real and imaginary parts are
/// separately reconstructed by the Chinese remainder theorem.
pub struct Term<'a> {
    pub index: usize,
    pub real: &'a BigInt,
    pub imag: Option<&'a BigInt>,
}

type Entry = (BigInt, BigInt);

fn sub(a: u64, b: u64, p: u64) -> u64 {
    if a >= b { a - b } else { a + p - b }
}

fn add(a: u64, b: u64, p: u64) -> u64 {
    let s = a + b;
    if s >= p { s - p } else { s }
}

fn modulus(x: &BigInt, p: u64) -> u64 {
    let r = x.iter_u64_digits().rev().fold(0, |r, d| {
        (((r as u128) << 64 | d as u128) % p as u128) as u64
    });
    if r != 0 && x.sign() == Sign::Minus {
        p - r
    } else {
        r
    }
}

/// Square an n-by-n matrix with sparse polynomial entries. `slots` is the
/// size of the output coefficient vectors. Each input entry has unique
/// indices. This returns None when the supplied size or derived bound
/// would exceed the supported transform / CRT range.
pub fn square(
    a: &[Vec<Term<'_>>],
    n: usize,
    slots: usize,
    gaussian: bool,
) -> Option<Vec<Vec<Entry>>> {
    let count = n.checked_mul(n)?;
    if count != a.len() || n == 0 || slots < 2 || slots > 8192 {
        return None;
    }
    let len = slots.next_power_of_two();
    if count.checked_mul(len)? > 1 << 19 || a.iter().flatten().any(|t| t.index > (slots - 1) / 2) {
        return None;
    }
    // The fourth modulus is a Proth prime: 3^((p-1)/2) == -1 (mod p)
    // for p = 163 * 2^54 + 1. The same witness supplies its 2-power roots.
    let ps = PRIMES.into_iter().chain([(2936346957045563393, 3)]);
    let bits = a
        .iter()
        .flatten()
        .map(|t| t.real.bits().max(t.imag.map_or(0, BigInt::bits)))
        .max()?;
    let overlaps = 2 * n * a.iter().map(Vec::len).max()?;
    if overlaps == 0 || bits > 120 {
        return None;
    }
    // Each component has at most two contributions per product of
    // coefficients, one matching right coefficient per left coefficient
    // at a fixed degree, and n products in the matrix dot product.
    let bound = BigInt::from(1) << (2 * bits + u64::from(overlaps.ilog2()) + 2);
    let mut product = BigInt::from(1);
    let mut primes = vec![];
    for pg in ps {
        product *= pg.0;
        primes.push(pg);
        if product >= bound {
            break;
        }
    }
    if product < bound {
        return None;
    }
    let mut out = vec![vec![(BigInt::ZERO, BigInt::ZERO); slots]; count];
    let mut prefix = BigInt::from(1);
    for (k, pg) in primes.into_iter().enumerate() {
        let pr = Prime::new(pg);
        let p = pr.p;
        let log_len = len.trailing_zeros();
        let tw = if k < PRIMES.len() {
            cached_tables(k, pr, log_len)
        } else {
            std::rc::Rc::new(tables(pr, log_len))
        };
        let imunit = pr.pow(pr.g, (p - 1) / 4);
        let load = |negative: bool| {
            let mut data = vec![0; count * len];
            for (row, entry) in data.chunks_exact_mut(len).zip(a) {
                for term in entry {
                    let real = modulus(term.real, p);
                    let imag = term
                        .imag
                        .filter(|_| gaussian)
                        .map_or(0, |part| pr.mul(modulus(part, p), imunit));
                    row[term.index] = if negative {
                        sub(real, imag, p)
                    } else {
                        add(real, imag, p)
                    };
                }
                forward(p, row, &tw.fwd);
            }
            let radix = ((1u128 << 64) % p as u128) as u64;
            let scale = pr.shoup(pr.mul(radix, pr.pow(len as u64, p - 2)));
            let mut result = vec![0; count * slots];
            let mut row = vec![0; len];
            for i in 0..n {
                for j in 0..n {
                    row.fill(0);
                    for l in 0..n {
                        let a = &data[(i * n + l) * len..][..len];
                        let b = &data[(l * n + j) * len..][..len];
                        for ((v, &a), &b) in row.iter_mut().zip(a).zip(b) {
                            *v = add(*v, pr.mont(a, b), p);
                        }
                    }
                    inverse(p, &mut row, &tw.inv);
                    for (out, &v) in result[(i * n + j) * slots..][..slots].iter_mut().zip(&row) {
                        // The inverse divides by len and restores the R
                        // removed by Montgomery's pointwise multiplication.
                        let plain = mul_shoup(v, scale.0, scale.1, p);
                        *out = if plain >= p { plain - p } else { plain };
                    }
                }
            }
            result
        };
        let pos = load(false);
        let neg = gaussian.then(|| load(true));
        let half = (p + 1) / 2;
        let ih = pr.mul(p - imunit, half);
        let inverse_prefix = pr.pow(modulus(&prefix, p), p - 2);
        let extend = |v: &mut BigInt, residue| {
            let digit = pr.mul(sub(residue, modulus(v, p), p), inverse_prefix);
            if digit != 0 {
                *v += &prefix * digit;
            }
        };
        for (j, (real, imag)) in out.iter_mut().flatten().enumerate() {
            if let Some(neg) = &neg {
                extend(real, pr.mul(add(pos[j], neg[j], p), half));
                extend(imag, pr.mul(sub(pos[j], neg[j], p), ih));
            } else {
                extend(real, pos[j]);
            }
        }
        prefix *= p;
    }
    let midpoint = &product >> 1usize;
    for (re, im) in out.iter_mut().flatten() {
        for v in [re, im] {
            if *v > midpoint {
                *v -= &product;
            }
        }
    }
    Some(out)
}

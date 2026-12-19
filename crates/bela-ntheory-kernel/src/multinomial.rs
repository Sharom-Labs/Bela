//! `sympy.ntheory.multinomial`: binomial and multinomial coefficient
//! tables, in SymPy's dict insertion order.

use std::collections::HashMap;

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

/// `binomial_coefficients(n)` as `[((k, n - k), C)]`.
pub fn binomial_coefficients(n: u64) -> Vec<((u64, u64), BigInt)> {
    let mut d: Vec<((u64, u64), BigInt)> = vec![((0, n), BigInt::one())];
    let set = |d: &mut Vec<((u64, u64), BigInt)>, k: (u64, u64), v: BigInt| match d
        .iter_mut()
        .find(|e| e.0 == k)
    {
        Some(e) => e.1 = v,
        None => d.push((k, v)),
    };
    set(&mut d, (n, 0), BigInt::one());
    let mut a = BigInt::one();
    for k in 1..=n / 2 {
        a = a * (n - k + 1) / k;
        set(&mut d, (k, n - k), a.clone());
        set(&mut d, (n - k, k), a.clone());
    }
    d
}

/// `binomial_coefficients_list(n)`.
pub fn binomial_coefficients_list(n: u64) -> Vec<BigInt> {
    let mut d = vec![BigInt::one(); n as usize + 1];
    let mut a = BigInt::one();
    for k in 1..=n / 2 {
        a = a * (n - k + 1) / k;
        d[k as usize] = a.clone();
        d[(n - k) as usize] = a.clone();
    }
    d
}

type Table = Vec<(Vec<u64>, BigInt)>;

fn lookup<'a>(r: &'a Table, t: &[u64]) -> &'a BigInt {
    &r.iter().find(|e| e.0 == t).expect("computed earlier").1
}

/// `multinomial_coefficients(m, n)`: `[(exponents, coefficient)]`.
pub fn multinomial_coefficients(m: usize, n: u64) -> Table {
    if m == 0 {
        return if n == 0 {
            vec![(vec![], BigInt::one())]
        } else {
            vec![]
        };
    }
    if m == 2 {
        return binomial_coefficients(n)
            .into_iter()
            .map(|((a, b), v)| (vec![a, b], v))
            .collect();
    }
    if m as u64 >= 2 * n && n > 1 {
        return multinomial_coefficients_iterator(m, n);
    }
    let mut t = vec![0u64; m];
    t[0] = n;
    let mut r: Table = vec![(t.clone(), BigInt::one())];
    let mut idx: HashMap<Vec<u64>, usize> = HashMap::new();
    idx.insert(t.clone(), 0);
    let mut j = if n > 0 { 0 } else { m };
    while j + 1 < m {
        let tj = t[j];
        if j > 0 {
            t[j] = 0;
            t[0] = tj;
        }
        let (start, mut v);
        if tj > 1 {
            t[j + 1] += 1;
            j = 0;
            start = 1;
            v = BigInt::zero();
        } else {
            j += 1;
            start = j + 1;
            v = r[idx[&t]].1.clone();
            t[j] += 1;
        }
        for k in start..m {
            if t[k] > 0 {
                t[k] -= 1;
                v += &r[idx[&t]].1;
                t[k] += 1;
            }
        }
        t[0] -= 1;
        let val = v * tj / (n - t[0]);
        idx.insert(t.clone(), r.len());
        r.push((t.clone(), val));
    }
    r
}

/// `multinomial_coefficients_iterator(m, n)`, collected.
pub fn multinomial_coefficients_iterator(m: usize, n: u64) -> Table {
    if (m as u64) < 2 * n || n == 1 {
        return multinomial_coefficients(m, n);
    }
    let mc = multinomial_coefficients(n as usize, n);
    let mc1: Vec<(Vec<u64>, BigInt)> = mc
        .into_iter()
        .map(|(k, v)| (k.into_iter().filter(|&x| x != 0).collect(), v))
        .collect();
    let get = |t: &[u64]| -> BigInt {
        let b: Vec<u64> = t.iter().copied().filter(|&x| x != 0).collect();
        lookup(&mc1, &b).clone()
    };
    let mut out: Table = vec![];
    let mut t = vec![0u64; m];
    t[0] = n;
    out.push((t.clone(), get(&t)));
    let mut j = if n > 0 { 0 } else { m };
    while j + 1 < m {
        let tj = t[j];
        if j > 0 {
            t[j] = 0;
            t[0] = tj;
        }
        if tj > 1 {
            t[j + 1] += 1;
            j = 0;
        } else {
            j += 1;
            t[j] += 1;
        }
        t[0] -= 1;
        out.push((t.clone(), get(&t)));
    }
    out
}

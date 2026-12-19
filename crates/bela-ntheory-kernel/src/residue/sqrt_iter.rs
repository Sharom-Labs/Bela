//! `sqrt_mod_iter` and `sqrt_mod` in SymPy's order: the roots modulo each
//! prime power combined by the CRT in `itertools.product` order, or in
//! `iproduct`'s diagonal order when some prime divides `a`.

use num_bigint::BigInt;
use num_traits::{Signed as _, Zero as _};

use super::sqrt::{SqrtPart, sqrt_mod_parts};
use crate::NResult;
use crate::modular::{crt1, crt2};

/// `_iproduct2` over two finite sequences of lengths `l1` and `l2`: the
/// index pairs in its order; `visit` returns false to stop (then this
/// returns false).
fn iproduct2(l1: usize, l2: usize, visit: &mut dyn FnMut(usize, usize) -> bool) -> bool {
    if l1 == 0 || l2 == 0 {
        return true;
    }
    let (mut len1, mut len2) = (1usize, 1usize);
    let mut n = 0usize;
    while n <= len1 + len2 {
        for m in (n + 1 - len1)..len2 {
            if !visit(n - m, m) {
                return false;
            }
        }
        n += 1;
        len1 = (len1 + 1).min(l1);
        len2 = (len2 + 1).min(l2);
    }
    true
}

/// The index tuples of `iproduct(*seqs)` for sequences of lengths `lens`.
fn iproduct(lens: &[usize], visit: &mut dyn FnMut(&[usize]) -> bool) -> bool {
    match lens {
        [] => visit(&[]),
        [l] => (0..*l).all(|i| visit(&[i])),
        [l1, l2] => iproduct2(*l1, *l2, &mut |i, j| visit(&[i, j])),
        [l1, rest @ ..] => {
            // `_iproduct2(first, iproduct(*others))`: the inner tuples in
            // their own order.
            let mut inner: Vec<Vec<usize>> = vec![];
            iproduct(rest, &mut |t| {
                inner.push(t.to_vec());
                true
            });
            let mut buf = Vec::with_capacity(lens.len());
            iproduct2(*l1, inner.len(), &mut |i, j| {
                buf.clear();
                buf.push(i);
                buf.extend_from_slice(&inner[j]);
                visit(&buf)
            })
        }
    }
}

/// `itertools.product` order.
fn product(lens: &[usize], visit: &mut dyn FnMut(&[usize]) -> bool) -> bool {
    if lens.contains(&0) {
        return true;
    }
    let mut idx = vec![0usize; lens.len()];
    loop {
        if !visit(&idx) {
            return false;
        }
        let mut k = lens.len();
        loop {
            if k == 0 {
                return true;
            }
            k -= 1;
            idx[k] += 1;
            if idx[k] < lens[k] {
                break;
            }
            idx[k] = 0;
        }
    }
}

/// `sqrt_mod_iter(a, p)`: each square root of `a` modulo `p` in SymPy's
/// order, until `visit` returns false.
pub fn sqrt_mod_iter(a: &BigInt, p: &BigInt, visit: &mut dyn FnMut(BigInt) -> bool) -> NResult<()> {
    let p = p.abs();
    if p.is_zero() {
        return Err("division by zero".to_string());
    }
    let Some((parts, diag)) = sqrt_mod_parts(a, &p) else {
        return Ok(());
    };
    let vals: Vec<Vec<BigInt>> = parts.iter().map(|(_, v)| SqrtPart::values(v)).collect();
    if vals.len() == 1 {
        for v in &vals[0] {
            if !visit(v.clone()) {
                break;
            }
        }
        return Ok(());
    }
    let ms: Vec<BigInt> = parts.iter().map(|(m, _)| m.clone()).collect();
    let (mm, e, s) = crt1(&ms);
    let lens: Vec<usize> = vals.iter().map(Vec::len).collect();
    let mut us = Vec::with_capacity(vals.len());
    let mut each = |idx: &[usize]| {
        us.clear();
        us.extend(idx.iter().zip(&vals).map(|(&i, v)| v[i].clone()));
        visit(crt2(&ms, &us, &mm, &e, &s))
    };
    if diag {
        iproduct(&lens, &mut each);
    } else {
        product(&lens, &mut each);
    }
    Ok(())
}

/// `sqrt_mod(a, p, all_roots)`: the root met first below `p/2` (or its
/// complement), all of them sorted, or none.
pub fn sqrt_mod(a: &BigInt, p: &BigInt, all_roots: bool) -> NResult<Vec<BigInt>> {
    if all_roots {
        let mut v = vec![];
        sqrt_mod_iter(a, p, &mut |r| {
            v.push(r);
            true
        })?;
        v.sort();
        return Ok(v);
    }
    let p = p.abs();
    let halfp: BigInt = &p / 2;
    let mut x = None;
    let mut found = None;
    sqrt_mod_iter(a, &p, &mut |r| {
        if r < halfp {
            found = Some(r);
            false
        } else if r > halfp {
            found = Some(&p - r);
            false
        } else {
            x = Some(r);
            true
        }
    })?;
    Ok(found.or(x).into_iter().collect())
}

#[cfg(test)]
#[path = "sqrt_iter/tests.rs"]
mod tests;

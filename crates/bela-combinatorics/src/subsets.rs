//! Subsets of a finite superset (SymPy's `subsets.Subset`), as the
//! indices of their elements in the superset, in the subset's order.
//! Binary and Gray-code ranks work on the bit strings of the subsets.

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

/// The bit string of a subset: `'1'` at the superset positions in it.
pub fn bitlist(indices: &[usize], n: usize) -> String {
    let mut bits = vec![b'0'; n];
    for &i in indices {
        bits[i] = b'1';
    }
    String::from_utf8(bits).unwrap()
}

/// The superset positions of the `'1'`s of a bit string.
pub fn from_bitlist(bits: &str) -> Vec<usize> {
    bits.bytes()
        .enumerate()
        .filter(|(_, b)| *b == b'1')
        .map(|(i, _)| i)
        .collect()
}

/// `int(bits, 2)`.
pub fn bits_value(bits: &str) -> BigInt {
    bits.bytes().fold(BigInt::zero(), |acc, b| {
        (acc << 1u32) + BigInt::from(u8::from(b == b'1'))
    })
}

/// `bin(n)[2:].rjust(width, '0')` for `n >= 0`.
pub fn value_bits(n: &BigInt, width: usize) -> String {
    let s = if n.is_zero() {
        "0".to_string()
    } else {
        n.to_str_radix(2)
    };
    format!("{s:0>width$}")
}

/// `iterate_binary(k)`: the subset `k` steps on in binary order.
pub fn iterate_binary(indices: &[usize], n: usize, k: &BigInt) -> Vec<usize> {
    let card = BigInt::one() << n;
    let v = bits_value(&bitlist(indices, n)) + k;
    let v = ((v % &card) + &card) % &card;
    from_bitlist(&value_bits(&v, n))
}

/// `next_lexicographic()`.
pub fn next_lexicographic(indices: &[usize], n: usize) -> Vec<usize> {
    if n == 0 {
        return vec![];
    }
    let mut idx = indices.to_vec();
    let remove = |idx: &mut Vec<usize>, x: usize| {
        if let Some(p) = idx.iter().position(|&y| y == x) {
            idx.remove(p);
        }
    };
    let mut i = n as isize - 1;
    let has = |idx: &Vec<usize>, x: isize| x >= 0 && idx.contains(&(x as usize));
    if has(&idx, i) {
        if has(&idx, i - 1) {
            remove(&mut idx, (i - 1) as usize);
        } else {
            remove(&mut idx, i as usize);
            i -= 1;
            while i >= 0 && !has(&idx, i) {
                i -= 1;
            }
            if i >= 0 {
                remove(&mut idx, i as usize);
                idx.push((i + 1) as usize);
            }
        }
    } else {
        while !has(&idx, i) && i >= 0 {
            i -= 1;
        }
        idx.push((i + 1) as usize);
    }
    idx
}

/// `prev_lexicographic()`.
pub fn prev_lexicographic(indices: &[usize], n: usize) -> Vec<usize> {
    if n == 0 {
        return vec![];
    }
    let mut idx = indices.to_vec();
    let has = |idx: &Vec<usize>, x: isize| x >= 0 && idx.contains(&(x as usize));
    let mut i = n as isize - 1;
    while i >= 0 && !has(&idx, i) {
        i -= 1;
    }
    let remove = |idx: &mut Vec<usize>, x: isize| {
        // Python's `list.remove` of a missing value raises; -1 never is.
        if let Some(p) = idx.iter().position(|&y| y as isize == x) {
            idx.remove(p);
        }
    };
    if i == 0 || has(&idx, i - 1) {
        remove(&mut idx, i);
    } else {
        if i >= 0 {
            remove(&mut idx, i);
            idx.push((i - 1) as usize);
        }
        idx.push(n - 1);
    }
    idx
}

/// `rank_lexicographic`.
pub fn rank_lexicographic(indices: &[usize], n: usize) -> BigInt {
    let mut idx = indices.to_vec();
    let mut rank = BigInt::zero();
    let mut i = 0;
    while !idx.is_empty() && i <= n {
        if let Some(p) = idx.iter().position(|&x| x == i) {
            idx.remove(p);
            rank += 1;
        } else {
            rank += BigInt::one() << (n - i - 1);
        }
        i += 1;
    }
    rank
}

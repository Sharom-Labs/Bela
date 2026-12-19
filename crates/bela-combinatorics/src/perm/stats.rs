//! Statistics and other derived objects of a permutation: ascents,
//! descents, runs, order, transpositions, the precedence and adjacency
//! matrices and the distances built on them, the Josephus permutation.

use std::collections::VecDeque;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::One as _;

use super::Af;
use super::forms::cyclic_form;
use crate::{Error, Result};

pub fn ascents(a: &[usize]) -> Vec<usize> {
    (0..a.len().saturating_sub(1))
        .filter(|&i| a[i] < a[i + 1])
        .collect()
}

pub fn descents(a: &[usize]) -> Vec<usize> {
    (0..a.len().saturating_sub(1))
        .filter(|&i| a[i] > a[i + 1])
        .collect()
}

/// `max()`: the largest moved point (0 for the empty permutation).
pub fn max(a: &[usize]) -> Result<usize> {
    if a.is_empty() {
        return Ok(0);
    }
    moved(a)
        .max()
        .ok_or_else(|| Error::value("max() iterable argument is empty"))
}

/// `min()`: the smallest moved point (0 for the empty permutation).
pub fn min(a: &[usize]) -> Result<usize> {
    if a.is_empty() {
        return Ok(0);
    }
    moved(a)
        .min()
        .ok_or_else(|| Error::value("min() iterable argument is empty"))
}

fn moved(a: &[usize]) -> impl Iterator<Item = usize> + '_ {
    a.iter()
        .enumerate()
        .filter(|(i, x)| *i != **x)
        .map(|e| *e.1)
}

/// `order()`: the lcm of the cycle lengths.
pub fn order(a: &[usize]) -> BigInt {
    cyclic_form(a)
        .iter()
        .fold(BigInt::one(), |acc, c| acc.lcm(&BigInt::from(c.len())))
}

/// `index()`: the sum of the descents.
pub fn index(a: &[usize]) -> usize {
    descents(a).iter().sum()
}

/// `runs()`: the maximal ascending runs.
pub fn runs(a: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &x in a {
        match out.last_mut() {
            Some(run) if x > *run.last().unwrap() => run.push(x),
            _ => out.push(vec![x]),
        }
    }
    out
}

/// `transpositions()`.
pub fn transpositions(a: &[usize]) -> Vec<(usize, usize)> {
    let mut res = Vec::new();
    for x in cyclic_form(a) {
        let first = x[0];
        if x.len() == 2 {
            res.push((x[0], x[1]));
        } else {
            res.extend(x[1..].iter().rev().map(|&y| (first, y)));
        }
    }
    res
}

/// The precedence matrix: `m[a[i]][a[j]] = 1` for `i < j`.
pub fn precedence_matrix(a: &[usize]) -> Vec<Vec<u8>> {
    let n = a.len();
    let mut m = vec![vec![0u8; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            m[a[i]][a[j]] = 1;
        }
    }
    m
}

/// The adjacency matrix: `m[a[i]][a[i + 1]] = 1`.
pub fn adjacency_matrix(a: &[usize]) -> Vec<Vec<u8>> {
    let n = a.len();
    let mut m = vec![vec![0u8; n]; n];
    for i in 0..n.saturating_sub(1) {
        m[a[i]][a[i + 1]] = 1;
    }
    m
}

fn common(m1: &[Vec<u8>], m2: &[Vec<u8>]) -> usize {
    let n = m1.len();
    let mut k = 0;
    for i in 0..n {
        for j in 0..n {
            if i != j && m1[i][j] * m2[i][j] == 1 {
                k += 1;
            }
        }
    }
    k
}

pub fn precedence_distance(a: &[usize], b: &[usize]) -> Result<i64> {
    if a.len() != b.len() {
        return Err(Error::value("The permutations must be of equal size."));
    }
    let n = a.len() as i64;
    let k = common(&precedence_matrix(a), &precedence_matrix(b)) as i64;
    Ok((n * (n - 1)) / 2 - k)
}

pub fn adjacency_distance(a: &[usize], b: &[usize]) -> Result<i64> {
    if a.len() != b.len() {
        return Err(Error::value("The permutations must be of the same size."));
    }
    let k = common(&adjacency_matrix(a), &adjacency_matrix(b)) as i64;
    Ok(a.len() as i64 - k - 1)
}

pub fn positional_distance(a: &[usize], b: &[usize]) -> Result<usize> {
    if a.len() != b.len() {
        return Err(Error::value("The permutations must be of the same size."));
    }
    Ok(a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).sum())
}

/// `josephus(m, n, s)`: the order in which every `m`-th of `n` people is
/// removed, the last `s` kept in order.
pub fn josephus(m: i64, n: usize, s: i64) -> Af {
    let m = m - 1;
    let mut q: VecDeque<usize> = (0..n).collect();
    let mut perm = Vec::with_capacity(n);
    while q.len() as i64 > s.max(1) {
        for _ in 0..m.max(0) {
            let x = q.pop_front().unwrap();
            q.push_back(x);
        }
        perm.push(q.pop_front().unwrap());
    }
    perm.extend(q);
    perm
}

//! Set and integer partitions (SymPy's `partitions`): restricted growth
//! strings (RGS) and their ranks, the blocks of a partition from its RGS,
//! the lexicographic successors and conjugate of integer partitions, and
//! random integer partitions.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use crate::{Error, Result};

/// `RGS_generalized(m)`: the `(m+1) x (m+1)` table with `d[0][j] = 1` and
/// `d[i][j] = j*d[i-1][j] + d[i-1][j+1]` for `j <= m - i`.
pub fn rgs_generalized(m: usize) -> Vec<Vec<BigInt>> {
    let mut d = vec![vec![BigInt::zero(); m + 1]; m + 1];
    for x in d[0].iter_mut() {
        *x = BigInt::one();
    }
    for i in 1..=m {
        for j in 0..m {
            if j <= m - i {
                d[i][j] = &d[i - 1][j] * j + &d[i - 1][j + 1];
            }
        }
    }
    d
}

/// The Bell number `B(m)`.
pub fn bell(m: usize) -> BigInt {
    let mut row = vec![BigInt::one()];
    for _ in 0..m {
        let mut next = vec![row.last().unwrap().clone()];
        for x in &row {
            let v = next.last().unwrap() + x;
            next.push(v);
        }
        row = next;
    }
    row[0].clone()
}

/// `RGS_enum(m)`: the number of restricted growth strings of length `m`.
pub fn rgs_enum(m: i64) -> BigInt {
    if m < 1 {
        BigInt::zero()
    } else {
        bell(m as usize)
    }
}

/// `RGS_unrank(rank, m)`.
pub fn rgs_unrank(rank: &BigInt, m: i64) -> Result<Vec<usize>> {
    if m < 1 {
        return Err(Error::value("The superset size must be >= 1"));
    }
    if rank.sign() == num_bigint::Sign::Minus || rgs_enum(m) <= *rank {
        return Err(Error::value("Invalid arguments"));
    }
    let m = m as usize;
    let mut l = vec![1usize; m + 1];
    let mut j = 1usize;
    let d = rgs_generalized(m);
    let mut rank = rank.clone();
    for i in 2..=m {
        let v = &d[m - i][j];
        let cr = v * j;
        if cr <= rank {
            l[i] = j + 1;
            rank -= cr;
            j += 1;
        } else {
            l[i] = (&rank / v + 1u32).to_usize().unwrap();
            rank = rank.mod_floor(v);
        }
    }
    Ok(l[1..].iter().map(|x| x - 1).collect())
}

/// `RGS_rank(rgs)`.
pub fn rgs_rank(rgs: &[usize]) -> BigInt {
    let n = rgs.len();
    let d = rgs_generalized(n);
    let mut rank = BigInt::zero();
    for i in 1..n {
        let k = n - i - 1;
        let m = *rgs[..i].iter().max().unwrap();
        rank += &d[k][m + 1] * rgs[i];
    }
    rank
}

/// `Partition.from_rgs`: for each block, the positions of its elements.
pub fn blocks_from_rgs(rgs: &[i64], n_elements: usize) -> Result<Vec<Vec<usize>>> {
    if rgs.len() != n_elements {
        return Err(Error::value("mismatch in rgs and element lengths"));
    }
    let max = rgs.iter().max().copied().unwrap_or(-1) + 1;
    let mut blocks: Vec<Vec<usize>> = vec![Vec::new(); max.max(0) as usize];
    for (j, &i) in rgs.iter().enumerate() {
        // Python indexing: negative indices count from the end.
        let k = if i < 0 { max + i } else { i };
        if k < 0 || k >= max {
            return Err(Error {
                kind: crate::ErrorKind::Index,
                message: "list index out of range".into(),
            });
        }
        blocks[k as usize].push(j);
    }
    if blocks.iter().any(|b| b.is_empty()) {
        return Err(Error::value("some blocks of the partition were empty."));
    }
    Ok(blocks)
}

/// `as_dict()` of an integer partition: `(part, multiplicity)` in order
/// (`group(partition, multiple=False)`).
pub fn group(parts: &[i64]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for &p in parts {
        match out.last_mut() {
            Some(e) if e.0 == p => e.1 += 1,
            _ => out.push((p, 1)),
        }
    }
    out
}

/// The parts of a multiset given as part -> multiplicity, largest first.
fn parts_of(d: &BTreeMap<i64, i64>) -> Vec<i64> {
    let mut out = Vec::new();
    for (&k, &v) in d.iter().rev() {
        for _ in 0..v.max(0) {
            out.push(k);
        }
    }
    out
}

fn dict_of(parts: &[i64]) -> (BTreeMap<i64, i64>, Vec<i64>) {
    let g = group(parts);
    let keys = g.iter().map(|e| e.0).collect();
    (g.into_iter().collect(), keys)
}

/// `next_lex()` of an integer partition of `integer`.
pub fn next_lex(parts: &[i64], integer: i64) -> Vec<i64> {
    let (mut d, key) = dict_of(parts);
    let at = |d: &BTreeMap<i64, i64>, k: i64| d.get(&k).copied().unwrap_or(0);
    let a = *key.last().unwrap();
    if a == integer {
        d.clear();
        d.insert(1, integer);
    } else if a == 1 {
        if at(&d, a) > 1 {
            *d.entry(a + 1).or_default() += 1;
            *d.entry(a).or_default() -= 2;
        } else {
            let b = key[key.len() - 2];
            *d.entry(b + 1).or_default() += 1;
            let v = (at(&d, b) - 1) * b;
            d.insert(1, v);
            d.insert(b, 0);
        }
    } else if at(&d, a) > 1 {
        if key.len() == 1 {
            d.clear();
            d.insert(a + 1, 1);
            d.insert(1, integer - a - 1);
        } else {
            let a1 = a + 1;
            *d.entry(a1).or_default() += 1;
            let v = at(&d, a) * a - a1;
            d.insert(1, v);
            d.insert(a, 0);
        }
    } else {
        let b = key[key.len() - 2];
        let b1 = b + 1;
        *d.entry(b1).or_default() += 1;
        let need = at(&d, b) * b + at(&d, a) * a - b1;
        d.insert(a, 0);
        d.insert(b, 0);
        d.insert(1, need);
    }
    parts_of(&d)
}

/// `prev_lex()` of an integer partition of `integer`.
pub fn prev_lex(parts: &[i64], integer: i64) -> Vec<i64> {
    let (mut d, keys) = dict_of(parts);
    let at = |d: &BTreeMap<i64, i64>, k: i64| d.get(&k).copied().unwrap_or(0);
    if keys == [1] {
        return vec![integer];
    }
    let last = *keys.last().unwrap();
    if last != 1 {
        *d.entry(last).or_default() -= 1;
        if last == 2 {
            d.insert(1, 2);
        } else {
            d.insert(last - 1, 1);
            d.insert(1, 1);
        }
    } else {
        let k2 = keys[keys.len() - 2];
        *d.entry(k2).or_default() -= 1;
        let mut left = at(&d, 1) + k2;
        let mut new = k2;
        d.insert(1, 0);
        while left != 0 {
            new -= 1;
            if left - new >= 0 {
                let add = left / new;
                *d.entry(new).or_default() += add;
                left -= at(&d, new) * new;
            }
        }
    }
    parts_of(&d)
}

/// `conjugate` of an integer partition (parts largest first).
pub fn conjugate(parts: &[i64]) -> Vec<i64> {
    let mut temp = parts.to_vec();
    temp.push(0);
    let mut k = temp[0];
    let mut b = vec![0i64; k.max(0) as usize];
    let mut j = 1usize;
    while k > 0 {
        while k > temp[j] {
            b[(k - 1) as usize] = j as i64;
            k -= 1;
        }
        j += 1;
    }
    b
}

/// A source of `randint(a, b)` draws (inclusive).
pub trait RandInt {
    fn randint(&mut self, a: i64, b: i64) -> Result<i64>;
}

/// `random_integer_partition(n, seed)`.
pub fn random_integer_partition(n: i64, rng: &mut dyn RandInt) -> Result<Vec<i64>> {
    random_integer_partition_by(n, |a, b| rng.randint(a, b).map(|v| (v, v))).map_err(|e| match e {
        RandomPartitionError::Input(e) | RandomPartitionError::Draw(e) => e,
    })
}

pub enum RandomPartitionError<E> {
    Input(Error),
    Draw(E),
}

/// Keep the original integer object's data (bools, integer subclasses,
/// symbolic integers) without moving partition mathematics into an adapter.
pub fn random_integer_partition_by<T: Clone, E>(
    n: i64,
    mut draw: impl FnMut(i64, i64) -> std::result::Result<(i64, T), E>,
) -> std::result::Result<Vec<T>, RandomPartitionError<E>> {
    use RandomPartitionError::{Draw, Input};
    if n < 1 {
        return Err(Input(Error::value("n must be a positive integer")));
    }
    let mut remaining = n;
    let mut parts = Vec::new();
    while remaining > 0 {
        let (k, data) = draw(1, remaining).map_err(Draw)?;
        if k < 1 || k > remaining {
            return Err(Input(Error::value(
                "random generator returned an out-of-bounds draw",
            )));
        }
        let (mult, _) = draw(1, remaining / k).map_err(Draw)?;
        if mult < 1 || mult > remaining / k {
            return Err(Input(Error::value(
                "random generator returned an out-of-bounds draw",
            )));
        }
        parts.push((k, mult, data));
        remaining -= k * mult;
    }
    parts.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
    Ok(parts
        .into_iter()
        .flat_map(|(_, m, data)| std::iter::repeat_n(data, m as usize))
        .collect())
}

/// `IntegerPartition(partition, integer)`: the parts, largest first (from
/// `(part, multiplicity)` pairs or a list of parts), checked against the
/// integer if given; returns `(integer, parts)`.
pub fn integer_partition(
    pairs: Option<Vec<(i64, i64)>>,
    parts: Vec<i64>,
    integer: Option<BigInt>,
) -> Result<(BigInt, Vec<i64>)> {
    let parts = match pairs {
        Some(mut pairs) => {
            pairs.sort_by(|a, b| b.cmp(a));
            pairs
                .into_iter()
                .filter(|p| p.1 != 0)
                .flat_map(|(k, v)| std::iter::repeat_n(k, v.max(0) as usize))
                .collect()
        }
        None => {
            let mut p = parts;
            p.sort_by(|a, b| b.cmp(a));
            p
        }
    };
    let sum = total(&parts);
    let integer = match integer {
        Some(i) => {
            if sum != i {
                return Err(Error::value(format!("Partition did not add to {i}")));
            }
            i
        }
        None => sum,
    };
    if parts.iter().any(|&p| p < 1) {
        return Err(Error::value(
            "All integer summands must be greater than one",
        ));
    }
    Ok((integer, parts))
}

/// The sum of the parts, for the checks of `IntegerPartition`.
pub fn total(parts: &[i64]) -> BigInt {
    parts.iter().map(|&p| BigInt::from(p)).sum()
}

/// Whether `v` fits an `i64`.
pub fn small(v: &BigInt) -> Option<i64> {
    v.to_i64()
}

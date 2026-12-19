//! Schur numbers and sum-free partitions (SymPy's `schur_number`).

use num_bigint::BigInt;

use crate::{Error, Result};

/// The known Schur numbers `S(1)..S(5)`.
pub fn known_schur_number(k: u64) -> Option<u64> {
    [1, 4, 13, 44, 160]
        .get((k as usize).wrapping_sub(1))
        .copied()
}

/// `SchurNumber(k).lower_bound()` for an integer `k >= 6` (the improved
/// bounds for 6 and 7, then `3*S(k-1) - 1`).
pub fn lower_bound(k: u64) -> Option<BigInt> {
    if k < 6 {
        return None;
    }
    let mut b = BigInt::from(536);
    if k >= 7 {
        b = BigInt::from(1680);
        for _ in 8..=k {
            b = b * 3 - 1;
        }
    }
    Some(b)
}

/// The number of sum-free subsets `schur_partition(n)` uses.
fn subsets_number(n: u64) -> Result<usize> {
    if n == 0 {
        return Err(Error::value("n must be a non-zero positive integer."));
    }
    if n <= 3 {
        return Ok(1);
    }
    // `math.ceil(math.log(2*n + 1, 3))`: `log(x)/log(3)` in floats.
    Ok((((2 * n + 1) as f64).ln() / 3f64.ln()).ceil() as usize)
}

/// `schur_partition(n)`: a partition of `1..=n` into sum-free sets.
pub fn schur_partition(n: u64) -> Result<Vec<Vec<u64>>> {
    let k = subsets_number(n)?;
    let mut sets: Vec<Vec<u64>> = match n {
        1 => vec![vec![1]],
        2 => vec![vec![1, 2]],
        3 => vec![vec![1, 2, 3]],
        _ => vec![vec![1, 4], vec![2, 3]],
    };
    while sets.len() < k {
        let mut next: Vec<Vec<u64>> = sets
            .iter()
            .map(|item| {
                let mut v: Vec<u64> = item.iter().map(|x| x * 3).filter(|&x| x <= n).collect();
                v.extend(item.iter().map(|x| x * 3 - 1).filter(|&x| x <= n));
                v
            })
            .collect();
        next.push(
            (0..=sets.len() as u64)
                .map(|k| 3 * k + 1)
                .filter(|&x| x <= n)
                .collect(),
        );
        sets = next;
        let missed: Vec<u64> = (sets.len() as u64..(n - 1) / 3 + 1)
            .map(|k| 3 * k + 1)
            .collect();
        sets.last_mut().unwrap().extend(missed);
    }
    Ok(sets)
}

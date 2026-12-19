//! Host-independent pieces used by the utilities binding migration.
//! Item equality/order and callbacks are supplied by the caller; no Python
//! objects or symbolic-engine dependency belong in this crate.

use crate::{Error, ErrorKind, Result};
use std::ops::Range;

/// Streaming adjacent runs: do not consume the next item until the callback
/// on the current item has completed (a callback may mutate the input).
pub fn collect_runs<T, E>(
    input: impl IntoIterator<Item = std::result::Result<T, E>>,
    mut continues: impl FnMut(&T, &T) -> std::result::Result<bool, E>,
) -> std::result::Result<Vec<Vec<T>>, E> {
    let mut output: Vec<Vec<T>> = Vec::new();
    for item in input {
        let item = item?;
        if let Some(run) = output.last_mut() {
            if continues(&item, run.last().unwrap())? {
                run.push(item);
                continue;
            }
        }
        output.push(vec![item]);
    }
    Ok(output)
}

/// Python's negative bin indices; the caller does integer conversion.
pub fn bin_index(index: i64, bins: usize) -> Result<usize> {
    let normalized = if index < 0 {
        bins as i128 + index as i128
    } else {
        index as i128
    };
    if normalized < 0 || normalized >= bins as i128 {
        return Err(Error {
            kind: ErrorKind::Index,
            message: "list index out of range".into(),
        });
    }
    Ok(normalized as usize)
}

/// The contiguous cuts prescribed by an integer partition's multiplicities.
pub fn bin_ranges(sizes: &[(i64, i64)]) -> Vec<Range<usize>> {
    let mut start = 0;
    let mut ranges = Vec::new();
    for &(size, count) in sizes {
        for _ in 0..count {
            let end = start + size as usize;
            ranges.push(start..end);
            start = end;
        }
    }
    ranges
}

/// Fold the prime powers of one multiset partition part. The caller supplies
/// its coefficient arithmetic, so this also works with symbolic factors.
pub fn product_of_powers<T, E>(
    part: impl IntoIterator<Item = std::result::Result<(T, T), E>>,
    one: T,
    mut power: impl FnMut(T, T) -> std::result::Result<T, E>,
    mut multiply: impl FnMut(T, T) -> std::result::Result<T, E>,
) -> std::result::Result<T, E> {
    let mut result = one;
    for entry in part {
        let (base, exponent) = entry?;
        result = multiply(result, power(base, exponent)?)?;
    }
    Ok(result)
}

/// Uniform OS-backed choice for a native caller's omitted `secrets.choice`.
/// Rejection avoids modulo bias; never substitute a seeded PRNG for secrets.
pub fn secure_index(upper: usize) -> Result<usize> {
    if upper == 0 {
        return Err(Error::value("Cannot choose from an empty sequence"));
    }
    let n = upper as u64;
    let threshold = n.wrapping_neg() % n;
    loop {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|e| Error::value(e.to_string()))?;
        let value = u64::from_le_bytes(bytes);
        if value >= threshold {
            return Ok((value % n) as usize);
        }
    }
}

#[cfg(test)]
#[path = "slim_ut1/tests.rs"]
mod tests;

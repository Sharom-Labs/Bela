//! Constructing permutations (`Permutation(...)` from an array form or a
//! list of cycles) and their other forms: cyclic, full cyclic, cycle
//! structure, support, `list(size)`, `resize`.

use super::Af;
use super::cycle::Cycle;
use crate::{Error, Result};

/// `Permutation(list)` for an array form, checked as SymPy checks it.
pub fn from_array(a: &[i64], size: Option<i64>) -> Result<Af> {
    let mut seen = std::collections::HashSet::new();
    if !a.iter().all(|x| seen.insert(*x)) {
        return Err(Error::value("there were repeated elements."));
    }
    let n = a.len() as i64;
    if !a.iter().all(|&x| 0 <= x && x < n) {
        let max = a.iter().max().copied().unwrap_or(0);
        return Err(Error::value(format!(
            "Integers 0 through {max} must be present."
        )));
    }
    if let Some(s) = size
        && !a.is_empty()
        && n > s
    {
        return Err(Error::value(format!(
            "max element should not exceed {}",
            s - 1
        )));
    }
    let mut af: Af = a.iter().map(|&x| x as usize).collect();
    extend(&mut af, size)?;
    Ok(af)
}

/// `Permutation([[...], ...])` for a list of cycles (not necessarily
/// disjoint: they are composed left to right).
pub fn from_cycles(cycles: &[Vec<i64>], size: Option<i64>) -> Result<Af> {
    let mut c = Cycle::default();
    for ci in cycles {
        if let Some(&largest) = ci.iter().max() {
            check_size(largest)?;
        }
        c = c.then(ci)?;
    }
    let mut af = c.list(None)?;
    extend(&mut af, size)?;
    Ok(af)
}

fn extend(af: &mut Af, size: Option<i64>) -> Result<()> {
    if let Some(s) = size
        && s > af.len() as i64
    {
        check_size(s)?;
        af.extend(af.len()..s as usize);
    }
    Ok(())
}

/// The largest number of points of a permutation: an array form of more points
/// takes above 32 GB.
const MAX_SIZE: i64 = 1 << 32;

/// An error for a size whose array form can't be held in memory.
pub fn check_size(size: i64) -> Result<()> {
    if size > MAX_SIZE {
        return Err(Error::value(format!(
            "a permutation of {size} points is too large"
        )));
    }
    Ok(())
}

/// `Permutation(*points, size=...)`: the cycle through `points`.
pub fn from_cycle_args(points: &[i64], size: Option<i64>) -> Result<Af> {
    if let Some(largest) = points.iter().copied().chain(size).max() {
        check_size(largest)?;
    }
    Cycle::from_points(points)?.list(size)
}

/// `Permutation(n, size=...)`: the identity on `0..=n`.
pub fn identity_upto(n: i64, size: Option<i64>) -> Result<Af> {
    if let Some(s) = size
        && n >= s
    {
        return Err(Error::value(format!("size is too small when max is {n}")));
    }
    check_size(n)?;
    Ok((0..(n + 1).max(0) as usize).collect())
}

/// `cyclic_form`: the cycles of length > 1, each starting at its smallest
/// point, sorted.
pub fn cyclic_form(a: &[usize]) -> Vec<Vec<usize>> {
    let mut unchecked = vec![true; a.len()];
    let mut out = Vec::new();
    for i in 0..a.len() {
        if unchecked[i] {
            let mut cycle = vec![i];
            unchecked[i] = false;
            let mut j = i;
            while unchecked[a[j]] {
                j = a[j];
                cycle.push(j);
                unchecked[j] = false;
            }
            if cycle.len() > 1 {
                out.push(cycle);
            }
        }
    }
    out.sort();
    out
}

/// `full_cyclic_form`: with the fixed points as singletons.
pub fn full_cyclic_form(a: &[usize]) -> Vec<Vec<usize>> {
    let mut rv = cyclic_form(a);
    rv.extend((0..a.len()).filter(|&i| a[i] == i).map(|i| vec![i]));
    rv.sort();
    rv
}

/// `cycle_structure` as `(length, count)` in SymPy's dict order: lengths
/// as first met in the cyclic form, then 1 for the fixed points.
pub fn cycle_structure(a: &[usize]) -> Vec<(usize, usize)> {
    let mut rv: Vec<(usize, usize)> = Vec::new();
    let mut singletons = a.len();
    for c in cyclic_form(a) {
        match rv.iter_mut().find(|e| e.0 == c.len()) {
            Some(e) => e.1 += 1,
            None => rv.push((c.len(), 1)),
        }
        singletons -= c.len();
    }
    if singletons > 0 {
        rv.push((1, singletons));
    }
    rv
}

/// `support`: the moved points.
pub fn support(a: &[usize]) -> Vec<usize> {
    (0..a.len()).filter(|&i| a[i] != i).collect()
}

/// `list(size)`.
pub fn list(a: &[usize], size: Option<i64>) -> Result<Af> {
    if a.is_empty() && size.is_none() {
        return Err(Error::value("must give size for empty Cycle"));
    }
    let mut rv = a.to_vec();
    if let Some(s) = size {
        if s > a.len() as i64 {
            check_size(s)?;
            rv.extend(a.len()..s as usize);
        } else {
            while let Some(&last) = rv.last() {
                if last != rv.len() - 1 {
                    break;
                }
                rv.pop();
            }
        }
    }
    Ok(rv)
}

/// `resize(n)`: `Ok(None)` when the size is unchanged.
pub fn resize(a: &[usize], n: usize) -> Result<Option<Af>> {
    let l = a.len();
    if n > l {
        check_size(i64::try_from(n).unwrap_or(i64::MAX))?;
        let mut af = a.to_vec();
        af.extend(l..n);
        return Ok(Some(af));
    }
    if n == l {
        return Ok(None);
    }
    let mut kept = Vec::new();
    for cycle in full_cyclic_form(a) {
        let (lo, hi) = (cycle[0], *cycle.iter().max().unwrap());
        if lo < n {
            if hi >= n {
                let items: Vec<String> = cycle.iter().map(|x| x.to_string()).collect();
                let t = if cycle.len() == 1 {
                    format!("({},)", items[0])
                } else {
                    format!("({})", items.join(", "))
                };
                return Err(Error::value(format!(
                    "The permutation cannot be resized to {n} because the cycle {t} may break."
                )));
            }
            kept.push(cycle);
        }
    }
    let kept: Vec<Vec<i64>> = kept
        .into_iter()
        .map(|c| c.into_iter().map(|x| x as i64).collect())
        .collect();
    if kept.is_empty() {
        return Ok(Some(Vec::new()));
    }
    from_cycles(&kept, None).map(Some)
}

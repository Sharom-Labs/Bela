//! CPython 3.14 keyword suggestions (Python/suggestions.c, PSF license).
//! Copyright (c) 2001 Python Software Foundation; All Rights Reserved.
//! See LICENSES/CPython.txt. Changes: native Rust byte-distance implementation
//! with fixed stack storage; no Python objects, allocation or interpreter calls.

fn distance(mut a: &[u8], mut b: &[u8], maximum: usize) -> usize {
    while !a.is_empty() && !b.is_empty() && a[0] == b[0] {
        a = &a[1..];
        b = &b[1..];
    }
    while !a.is_empty() && !b.is_empty() && a.last() == b.last() {
        a = &a[..a.len() - 1];
        b = &b[..b.len() - 1];
    }
    if a.is_empty() || b.is_empty() {
        return (a.len() + b.len()) * 2;
    }
    if a.len() > 40 || b.len() > 40 || a.len().abs_diff(b.len()) * 2 > maximum {
        return maximum + 1;
    }
    let mut row = [0; 41];
    for (i, item) in row.iter_mut().take(a.len() + 1).enumerate() {
        *item = i * 2;
    }
    for (j, &right) in b.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = (j + 1) * 2;
        for (i, &left) in a.iter().enumerate() {
            let old = row[i + 1];
            let cost = if left == right {
                0
            } else if left.eq_ignore_ascii_case(&right) {
                1
            } else {
                2
            };
            row[i + 1] = (diagonal + cost).min(row[i] + 2).min(old + 2);
            diagonal = old;
        }
    }
    row[a.len()]
}

pub(super) fn suggestion<'a>(name: &str, candidates: &[&'a str]) -> Option<&'a str> {
    if candidates.len() >= 750 {
        return None;
    }
    let mut best = None;
    let mut best_distance = usize::MAX;
    for &candidate in candidates {
        if name == candidate {
            continue;
        }
        let maximum =
            ((name.len() + candidate.len() + 3) * 2 / 6).min(best_distance.saturating_sub(1));
        let cost = distance(name.as_bytes(), candidate.as_bytes(), maximum);
        if cost <= maximum {
            best = Some(candidate);
            best_distance = cost;
        }
    }
    best
}

#[cfg(test)]
#[path = "suggestions/tests.rs"]
mod tests;

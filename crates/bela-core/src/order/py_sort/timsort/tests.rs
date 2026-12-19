//! Stored CPython 3.14 `list.sort` comparison traces and permutations.

mod cases;
use cases::CASES;

const PRIME: u64 = 0x100000001B3;
const OFFSET: u64 = 0xCBF29CE484222325;

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

fn inputs(shape: u8, n: usize, seed: u64) -> (Vec<u64>, Vec<u64>) {
    let mut g = seed;
    let m = (n / 4).max(1) as u64;
    let (mut a, mut b) = (vec![], vec![]);
    for i in 0..n as u64 {
        let r = lcg(&mut g);
        a.push(match shape {
            0 => r % m,
            1 => i + if r % 3 == 0 { r % 10 } else { 0 },
            2 => n as u64 - i + if r % 5 == 0 { r % 4 } else { 0 },
            _ => i % (1 + seed % 17),
        });
        b.push(lcg(&mut g) % m);
    }
    (a, b)
}

fn less(rule: u8, a: &[u64], b: &[u64], i: usize, j: usize) -> bool {
    match rule {
        0 => a[i] < a[j],
        1 => a[i] < a[j] && b[i] < b[j],
        _ => (a[i] * 31 + a[j] * 17 + b[i]) % 5 < 2,
    }
}

#[test]
fn timsort_replays_cpython_on_total_partial_and_inconsistent_orders() {
    for &(rule, shape, n, seed, reverse, count, trace, perm) in CASES {
        let (a, b) = inputs(shape, n, seed);
        let mut items: Vec<usize> = (0..n).collect();
        let (mut got_count, mut got_trace) = (0, OFFSET);
        if reverse {
            items.reverse();
        }
        super::sort_for(14, &mut items, &mut |&i: &usize, &j: &usize| {
            got_count += 1;
            got_trace = (got_trace ^ i as u64).wrapping_mul(PRIME);
            got_trace = (got_trace ^ j as u64).wrapping_mul(PRIME);
            Ok::<_, ()>(less(rule, &a, &b, i, j))
        })
        .unwrap();
        if reverse {
            items.reverse();
        }
        let got_perm = items
            .iter()
            .fold(OFFSET, |h, &i| (h ^ i as u64).wrapping_mul(PRIME));
        let case = (rule, shape, n, seed, reverse);
        assert_eq!(got_count, count, "comparisons {case:?}");
        assert_eq!(got_trace, trace, "trace {case:?}");
        assert_eq!(got_perm, perm, "permutation {case:?}");
    }
}

#[test]
fn a_failed_comparison_leaves_a_permutation() {
    let mut items: Vec<usize> = (0..300).rev().chain(0..300).collect();
    let mut calls = 0;
    let result = super::sort_for(14, &mut items, &mut |x: &usize, y: &usize| {
        calls += 1;
        if calls == 700 { Err("boom") } else { Ok(x < y) }
    });
    assert_eq!(result, Err("boom"));
    let mut seen = items.clone();
    seen.sort();
    let mut expected: Vec<usize> = (0..300).chain(0..300).collect();
    expected.sort();
    assert_eq!(seen, expected);
}

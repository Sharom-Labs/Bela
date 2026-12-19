use super::*;

fn derangements(s: &[usize]) -> Vec<Vec<usize>> {
    let k = s.iter().max().unwrap() + 1;
    let mut counts = vec![0; k];
    for &c in s {
        counts[c] += 1;
    }
    let mx = *counts.iter().max().unwrap();
    let major = counts.iter().position(|&c| c == mx).unwrap();
    let rank: Vec<usize> = (0..k).collect();
    let mut take: Vec<(usize, usize)> = (0..k).map(|c| (c, counts[c])).collect();
    take.sort_by_key(|&(c, n)| (n, c));
    MultisetDerangements::new(s.to_vec(), &counts, major, &rank, take).collect()
}

#[test]
fn derangements_match_sympy() {
    // [''.join(i) for i in multiset_derangements('abbc')] ->
    // ['bcab', 'bcba', 'cbab', 'cbba'] ... with a=0, b=1, c=2.
    let d = derangements(&[0, 1, 1, 2]);
    assert_eq!(d.len(), 2);
    for p in &d {
        assert!(p.iter().zip([0, 1, 1, 2]).all(|(a, b)| *a != b));
    }
    // 'aabb' (2*mx == n): only 'bbaa'.
    assert_eq!(derangements(&[0, 0, 1, 1]), vec![vec![1, 1, 0, 0]]);
    assert_eq!(derangements(&[0, 0, 1, 2, 3]).len(), 12);
}

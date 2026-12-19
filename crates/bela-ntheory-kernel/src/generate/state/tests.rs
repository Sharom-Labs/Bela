use super::*;

#[test]
fn extend_and_search() {
    let mut s = Sieve::default();
    s.extend(30).unwrap();
    assert_eq!(s.list, [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]);
    assert_eq!(s.search(25, 25).unwrap(), (9, 10));
    assert_eq!(s.search(23, 23).unwrap(), (9, 9));
    let mut t = Sieve::default();
    t.extend_to_no(9).unwrap();
    assert_eq!(t.list, [2, 3, 5, 7, 11, 13, 17, 19, 23]);
    assert_eq!(t.block_primerange(18, 31).unwrap(), [19, 23, 29]);
    for interval in [1, 10, 11] {
        let mut u = Sieve::new(interval);
        u.extend(1000).unwrap();
        assert_eq!(u.list, crate::generate::sieve(1001));
    }
}

#[test]
fn tables() {
    let mut s = Sieve::default();
    let mut r = TotientRange::new(7, 18);
    let mut got = vec![];
    while let Some(x) = r.next(&mut s).unwrap() {
        got.push(x);
    }
    assert_eq!(got, [6, 4, 6, 4, 10, 4, 12, 6, 8, 8, 16]);
    let mut m = MobiusRange::new(7, 18);
    let mut got = vec![];
    while let Some(x) = m.next(&mut s).unwrap() {
        got.push(x);
    }
    assert_eq!(got, [-1, 0, 0, 1, -1, 0, -1, 1, 1, 0, -1]);
    // An abandoned generator leaves the raw table, as SymPy's.
    let mut s = Sieve::default();
    let mut r = TotientRange::new(1, 10);
    assert_eq!(r.next(&mut s).unwrap(), Some(1));
    assert_eq!(s.tlist, [0, 1, 1, 2, 2, 4, 6, 7, 8, 9]);
}

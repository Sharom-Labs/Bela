use super::*;

#[test]
fn bell_necklaces_forests() {
    let b: Vec<Vec<i64>> = Bell::new(4).collect();
    assert_eq!(b.len(), 24);
    assert_eq!(b[1], vec![0, 1, 3, 2]);
    let n: Vec<Vec<i64>> = Necklaces::new(4, 2, false).collect();
    assert_eq!(n.len(), 6);
    assert_eq!(Necklaces::new(6, 3, true).count(), 92);
    let f: Vec<Vec<i64>> = OrientedForest::new(4).collect();
    assert_eq!(f.len(), 9);
    assert_eq!(f[0], vec![0, 1, 2, 3]);
}

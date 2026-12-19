use super::*;
#[test]
fn provenance_and_independent_caches() {
    let mut seq = State::from_sequence(vec![0, 1]);
    assert_eq!(seq.nodes, 4);
    assert!(!seq.tree_given);
    assert!(seq.tree().iter().flatten().any(|v| !v.1));
    let tree = seq
        .tree()
        .into_iter()
        .map(|e| e.into_iter().map(|v| v.0).collect())
        .collect();
    let mut tree = State::from_tree(tree).unwrap();
    assert!(tree.tree_given);
    assert_eq!(seq.prufer(), tree.prufer());
    assert_eq!(seq.rank(), tree.rank());
    assert_eq!(seq.size(), BigInt::from(16));
    let mut copy = seq.clone();
    assert_eq!(copy.rank(), seq.rank());
}

use super::*;

#[test]
fn hashes_match_cpython() {
    // hash((7, 4)), hash((0, 13)), hash(()) in CPython 3.14
    assert_eq!(tuple_hash(&[]), 5740354900026072187);
    let b = |i: i64| BigInt::from(i);
    assert_eq!(int_hash(&b(-1)), -2);
    assert_eq!(int_hash(&(BigInt::from(1u64) << 61)), 1);
    assert_eq!(tuple_hash(&[b(7), b(4)]), 3189257758429990177);
    assert_eq!(tuple_hash(&[b(0), b(13)]), 5942544551316880201);
}

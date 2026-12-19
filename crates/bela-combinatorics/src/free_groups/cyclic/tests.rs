use super::Word;

#[test]
fn cyclic_conjugates_cover_distinct_rotations() {
    assert_eq!(Word::identity().cyclic_conjugates(), vec![Word::identity()]);
    assert_eq!(
        Word::from_letters(&[1, 1, 1]).cyclic_conjugates(),
        vec![Word::from_letters(&[1, 1, 1])]
    );
    assert_eq!(
        Word::from_letters(&[1, 1, 2]).cyclic_conjugates(),
        vec![
            Word::from_letters(&[1, 1, 2]),
            Word::from_letters(&[1, 2, 1]),
            Word::from_letters(&[2, 1, 1])
        ]
    );
}

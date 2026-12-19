use super::latex;

#[test]
fn forms() {
    assert_eq!(latex(&[], true), r"\left( \right)");
    assert_eq!(
        latex(&[0, 3, 2, 1, 6, 5, 4], true),
        r"\left( 1\; 3\right)\left( 4\; 6\right)"
    );
    assert_eq!(
        latex(&[1, 0, 2], true),
        r"\left( 0\; 1\right)\left( 2\right)"
    );
    assert_eq!(
        latex(&[1, 0], false),
        r"\begin{pmatrix} 0 & 1 \\ 1 & 0 \end{pmatrix}"
    );
}

use super::*;
#[test]
fn empty_matrices_never_invoke_the_callback() {
    let c = Context::new();
    let m = Matrix::new(0, 3, vec![]);
    let out = m
        .applyfunc(&c, |_| panic!("empty mapping called callback"))
        .unwrap();
    assert_eq!((out.rows, out.cols), (0, 3));
}

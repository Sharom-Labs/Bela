use super::ndarray_layout;
use std::convert::Infallible;

#[test]
fn each_block_uses_its_own_column_axis() {
    crate::test_support::install_subsystems();
    let entries: Vec<_> = (0..24).map(|n| n.to_string()).collect();
    let mut widths = Vec::new();
    let result = ndarray_layout(&[2, 3, 4], entries.into_iter().map(Ok), |cols, body| {
        widths.push(cols);
        Ok::<_, Infallible>(format!("<{cols}>{body}</{cols}>"))
    })
    .unwrap();
    assert_eq!(widths, [4, 4, 2]);
    assert_eq!(
        result,
        "<2><4>0 & 1 & 2 & 3\\\\4 & 5 & 6 & 7\\\\8 & 9 & 10 & 11</4> & <4>12 & 13 & 14 & 15\\\\16 & 17 & 18 & 19\\\\20 & 21 & 22 & 23</4></2>"
    );
}

#[test]
fn block_errors_propagate_without_fallback() {
    crate::test_support::install_subsystems();
    let result = ndarray_layout(&[2, 3], (0..6).map(|_| Ok("x".into())), |_, _| {
        Err::<String, _>("block failed")
    });
    assert_eq!(result, Err("block failed"));
}

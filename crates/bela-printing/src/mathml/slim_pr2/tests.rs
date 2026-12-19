use super::*;

#[test]
fn callbacks_remain_row_major_and_stop_at_error() {
    crate::test_support::install_subsystems();
    let mut seen = Vec::new();
    let result = matrix(2, 2, true, |i, j| {
        seen.push((i, j));
        if (i, j) == (1, 0) {
            Err("cell")
        } else {
            Ok(Xml::leaf("mi", "x"))
        }
    });
    assert_eq!(result, Err("cell"));
    assert_eq!(seen, [(0, 0), (0, 1), (1, 0)]);
}

#[test]
fn empty_matrix_and_delimiters() {
    crate::test_support::install_subsystems();
    let table = matrix(0, 0, true, |_, _| -> Result<Xml, ()> { unreachable!() }).unwrap();
    assert_eq!(delimit_matrix(table.clone(), "").to_xml(), table.to_xml());
    assert_eq!(
        delimit_matrix(table, "[").to_xml(),
        "<mrow><mo>[</mo><mtable/><mo>]</mo></mrow>"
    );
}

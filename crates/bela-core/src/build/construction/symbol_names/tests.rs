use super::*;

#[test]
fn incr() {
    assert_eq!(numbered_string_incr("x"), "x0");
    assert_eq!(numbered_string_incr("x9"), "x10");
    assert_eq!(numbered_string_incr(""), "0");
}

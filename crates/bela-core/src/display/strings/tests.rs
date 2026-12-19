use super::*;
#[test]
fn string_repr_quotes_and_all_escape_widths() {
    assert_eq!(py_str_repr("'"), "\"'\"");
    assert_eq!(py_str_repr("'\""), "'\\'\"'");
    assert_eq!(py_str_repr("\n\t\r\\"), "'\\n\\t\\r\\\\'");
    assert_eq!(
        py_str_repr("\0\u{85}\u{a0}\u{ad}\u{200d}\u{e000}\u{10ffff}"),
        "'\\x00\\x85\\xa0\\xad\\u200d\\ue000\\U0010ffff'"
    );
    assert_eq!(py_str_repr("e\u{301} 🙂"), "'e\u{301} 🙂'");
}

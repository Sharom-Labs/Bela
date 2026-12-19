use super::*;
#[test]
fn weighted_bytes_affixes_limits_and_first_candidate_ties() {
    assert_eq!(suggestion("p1", &["self", "l1", "l2"]), Some("l1"));
    assert_eq!(suggestion("p1", &["self", "x", "y", "pt"]), Some("pt"));
    assert_eq!(suggestion("Self", &["self"]), Some("self"));
    assert_eq!(suggestion("SELF", &["self"]), None);
    assert_eq!(suggestion("α", &["β"]), Some("β"));
    assert_eq!(suggestion("unknown", &["self", "x", "y"]), None);
    assert_eq!(suggestion("arg", &["args"; 750]), None);
    assert_eq!(suggestion("arg", &["arg"]), None);
    let prefix = "a".repeat(60);
    assert_eq!(
        distance(
            format!("{prefix}b").as_bytes(),
            format!("{prefix}c").as_bytes(),
            2
        ),
        2
    );
    assert_eq!(distance(&[b'a'; 41], &[b'b'; 41], 100), 101);
}

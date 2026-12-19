use super::*;
#[test]
fn traversal_skip_and_reset() {
    let mut state = State::new(2, None, None).unwrap();
    let mut traversal = Traversal::new(None, None);
    assert_eq!(traversal.next(&mut state).unwrap(), Some("00".into()));
    state.skip();
    assert_eq!(traversal.next(&mut state).unwrap(), Some("11".into()));
    assert_eq!(traversal.next(&mut state).unwrap(), Some("10".into()));
    assert_eq!(traversal.next(&mut state).unwrap(), None);
    assert_eq!(state.code(), "00");
}

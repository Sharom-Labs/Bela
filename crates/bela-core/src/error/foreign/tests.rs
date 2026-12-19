use super::*;
use crate::Error;

#[derive(Debug)]
struct ReentrantDrop;
impl fmt::Display for ReentrantDrop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("callback failure")
    }
}
impl ForeignException for ReentrantDrop {
    fn kind(&self) -> ExceptionKind {
        ExceptionKind::Other
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
impl Drop for ReentrantDrop {
    fn drop(&mut self) {
        assert!(crate::build::deferred_error_pending());
    }
}

#[test]
fn discarded_payload_drops_outside_error_slot_borrow() {
    let first = Error::InvalidArgument("first failure".into());
    crate::defer_error(first.clone());
    crate::defer_error(Error::Foreign(ForeignError::new(ReentrantDrop)));
    assert_eq!(crate::take_pending_error(), Some(first));
}

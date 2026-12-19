use super::*;

#[test]
fn singleton_validation_and_setexpr_selector_are_shared() {
    let c = Context::new();
    assert!(
        matches!(class("bogus"), Err(Error::InvalidArgument(message)) if message == "unknown set class bogus")
    );
    assert!(
        matches!(singleton(&c, "Interval"), Err(Error::InvalidArgument(message)) if message == "Interval is not a singleton")
    );
    assert!(matches!(
        singleton(&c, "Integers").unwrap().node(),
        Node::Compound(Compound::Integers, _)
    ));
    assert!(set_operation("add").is_ok());
    assert!(
        matches!(set_operation("bogus"), Err(Error::InvalidArgument(message)) if message == "unknown set operation bogus")
    );
}

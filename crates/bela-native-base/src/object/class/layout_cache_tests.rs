#[test]
fn cached_membership_matches_schema_scan() {
    for name in super::all()
        .map(|spec| spec.name)
        .chain(["Pow", "Symbol", "not-a-class"])
    {
        assert_eq!(
            super::has_basic_slots(name),
            super::all().any(|spec| spec.name == name
                && matches!(super::layout(spec), super::Layout::BasicSlots { .. }))
        );
    }
}

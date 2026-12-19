use super::*;

#[test]
fn import_preserves_private_storage_children() {
    let source = Context::new();
    let target = Context::new();
    let children = vec![
        source.int(0),
        source.symbol("x"),
        source.intern(Node::Str("domain".into())),
    ];
    let original = source.intern(Node::Compound(Compound::Poly, children.into()));
    let imported = target.import(&original).unwrap();
    assert_eq!(imported.node().storage_args().len(), 3);
    assert!(
        imported
            .node()
            .storage_args()
            .iter()
            .all(|a| target.owns(a))
    );
    assert_eq!(source.import(&imported).unwrap(), original);
}

#[test]
fn import_preserves_order_and_associative_state() {
    let source = Context::new();
    let target = Context::new();
    let original = source.intern_with(
        Node::Add(vec![source.symbol("y"), source.symbol("x")].into()),
        true,
        AssocState::Commutative(None),
    );
    let imported = target.import(&original).unwrap();
    assert!(imported.is_ordered());
    assert_eq!(imported.assoc_state(), original.assoc_state());
    assert_eq!(source.import(&imported).unwrap(), original);
    assert!(imported.args().iter().all(|a| target.owns(a)));
}

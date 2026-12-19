use super::*;

#[test]
fn reentrant_lru_preserves_inner_entry() {
    clear();
    let c = Context::new();
    let args = vec![c.symbol("reentrant_constructor")];
    let outer = memo(&c, 0, args.clone(), |_| {
        assert_eq!(memo(&c, 0, args.clone(), |_| c.int(71)), c.int(71));
        c.int(72)
    });
    assert_eq!(outer, c.int(72));
    assert_eq!(
        memo(&c, 0, args, |_| panic!("an inner cache entry")),
        c.int(71)
    );
    clear();
}

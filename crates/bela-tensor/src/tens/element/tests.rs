use super::*;

#[test]
fn index_map_dict_does_not_require_a_host_class() {
    let ctx = Context::new();
    let pairs = vec![(ctx.symbol("j"), ctx.int(1)), (ctx.symbol("i"), ctx.int(2))];
    let map = dict(&ctx, &pairs).unwrap();
    assert!(bela_core::containers::is_native_dict(&map));
    assert_eq!(map.args().len(), 2);
    for pair in &pairs {
        assert!(
            map.args()
                .iter()
                .any(|item| item.args() == [pair.0.clone(), pair.1.clone()])
        );
    }
}

use super::*;
#[test]
fn stored_entries_preserve_coordinates_and_float_zero() {
    let c = Context::new();
    let m = Matrix::new(2, 2, vec![c.zero(), c.float(0.0), c.symbol("x"), c.int(2)]);
    assert_eq!(
        m.stored_items().map(|(key, _)| key).collect::<Vec<_>>(),
        vec![(0, 1), (1, 0), (1, 1)]
    );
    assert_eq!(m.nonzero_iterator_name(), "generator");
    let exact = Matrix::new(1, 2, vec![c.zero(), c.one()]);
    assert_eq!(exact.nonzero_iterator_name(), "map");
    assert_eq!(Matrix::new(2, 0, vec![]).stored_items().count(), 0);
}

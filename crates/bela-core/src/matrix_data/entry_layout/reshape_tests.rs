use super::*;
use crate::Context;

#[test]
fn reshape_regroups_dictionary_order_and_rebuilds_domain() {
    let c = Context::new();
    let mut matrix = Matrix::zeros(&c, 2, 3);
    let mut layout = EntryLayout::new(&matrix);
    for (i, j, value) in [(1, 2, 6), (0, 1, 2), (1, 0, 4)] {
        layout.set(&mut matrix, i, j, c.int(value));
    }
    layout.symbolic_keys();
    layout.domain = EntryDomain::Expression;
    let result = matrix.reshape(1, 6).unwrap();
    let reshaped = layout.reshaped(&matrix, &result, false);
    assert_eq!(reshaped.domain, EntryDomain::Integer);
    assert_eq!(
        reshaped
            .items(&result)
            .map(|(key, _)| key)
            .collect::<Vec<_>>(),
        [(0, 5), (0, 3), (0, 1)]
    );
    assert!(
        reshaped
            .items(&result)
            .all(|((i, j), _)| reshaped.key_kind(i, j) == (true, true))
    );
    assert!(matrix.reshape(usize::MAX, 2).is_err());
    let empty = Matrix::zeros(&c, 0, 0);
    assert!(empty.reshape(usize::MAX, 2).is_err());
    assert_eq!(
        EntryLayout::new(&empty)
            .reshaped(&empty, &empty, false)
            .items(&empty)
            .count(),
        0
    );
}

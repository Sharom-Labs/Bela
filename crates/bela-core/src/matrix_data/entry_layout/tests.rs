use super::*;
use crate::Context;
#[test]
fn reinsertion_order_and_domain_history_are_independent_of_flat_data() {
    let c = Context::new();
    let mut m = Matrix::new(2, 2, vec![c.one(), c.int(2), c.int(3), c.zero()]);
    let mut layout = EntryLayout::new(&m);
    layout.set(&mut m, 0, 0, c.zero());
    layout.set(&mut m, 0, 0, c.int(4));
    assert_eq!(
        layout.items(&m).map(|(key, _)| key).collect::<Vec<_>>(),
        vec![(0, 1), (0, 0), (1, 0)]
    );
    layout.set(&mut m, 0, 0, c.float(0.0));
    assert_eq!(m.get(0, 0), &c.zero());
    assert_eq!(layout.domain, EntryDomain::Expression);
    layout.set(&mut m, 0, 0, c.int(4));
    assert_eq!(layout.domain, EntryDomain::Expression);
    let t = m.transpose();
    let transposed = layout.transpose();
    assert_eq!(
        transposed.items(&t).map(|(key, _)| key).collect::<Vec<_>>(),
        vec![(1, 0), (0, 0), (0, 1)]
    );
    let mapped = transposed.mapped(&t, false);
    assert_eq!(mapped.domain, EntryDomain::Integer);
    layout.fill(&mut m, c.zero());
    assert_eq!(layout.items(&m).count(), 0);
    assert_eq!(layout.domain, EntryDomain::Expression);
}
#[test]
fn extraction_preserves_domain_and_sdm_duplicate_axis_order() {
    let c = Context::new();
    let matrix = Matrix::new(2, 3, [0, 2, 0, 3, 0, 4].map(|n| c.int(n)).to_vec());
    let layout = EntryLayout::new(&matrix);
    let (rows, cols) = ([1, 1, 0], [2, 1]);
    let extracted = matrix.extract(&rows, &cols);
    let selected = layout.extracted(&rows, &cols);
    assert_eq!(
        selected
            .items(&extracted)
            .map(|(key, _)| key)
            .collect::<Vec<_>>(),
        vec![(2, 1), (0, 0), (1, 0)]
    );
    let matrix = Matrix::new(1, 2, vec![c.symbol("x"), c.zero()]);
    let layout = EntryLayout::new(&matrix).extracted(&[0], &[1]);
    assert_eq!(layout.domain, EntryDomain::Expression);
    assert!(layout.rows.is_empty());
    assert_eq!(layout.domain.iterator_name(), "generator");
}

use super::*;
use crate::Context;

fn eager(seq: &mut [Expr]) {
    let mut keys = SortKeys;
    let mut keyed: Vec<_> = seq
        .iter()
        .map(|e| (node_count(e), keys.key(e), e.clone()))
        .collect();
    keyed.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    for (slot, (_, _, e)) in seq.iter_mut().zip(keyed) {
        *slot = e;
    }
}

#[test]
fn lazy_keys_preserve_eager_order_ties_and_duplicates() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let rows = vec![
        x.clone(),
        y.clone(),
        c.one(),
        c.number(Number::float(0.5).unwrap()),
        c.func_(Func::Sin, vec![x.clone()]),
        c.func_(Func::Cos, vec![y.clone()]),
        c.add_(vec![x.clone(), y.clone()]),
        c.pow_(&x, &c.int(3)),
        x.clone(),
    ];
    for length in 0..=rows.len() {
        for shift in 0..rows.len() {
            let mut actual = rows.clone();
            actual.rotate_left(shift);
            actual.truncate(length);
            if shift % 2 == 0 {
                actual.reverse();
            }
            let mut expected = actual.clone();
            eager(&mut expected);
            ordered(&mut actual);
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn nan_node_counts_retain_the_original_comparator() {
    use crate::expr::Compound;
    let c = Context::new();
    let x = c.symbol("x");
    let huge = c.number(Number::Integer(crate::number::Integer::from_big(
        num_bigint::BigInt::from(1) << 2048_u32,
    )));
    let tuple = |v| c.intern(Node::Compound(Compound::Tuple, vec![x.clone(), v].into()));
    let derivative = c.intern(Node::Compound(
        Compound::Derivative,
        vec![x.clone(), tuple(huge.clone()), tuple(c.neg_(&huge))].into(),
    ));
    assert!(node_count(&derivative).is_nan());
    for rows in [vec![derivative.clone(), x.clone()], vec![x, derivative]] {
        let mut expected = rows.clone();
        eager(&mut expected);
        let mut actual = rows;
        ordered(&mut actual);
        assert_eq!(actual, expected);
    }
}

#[test]
fn a_tree_of_any_depth_is_counted() {
    use crate::expr::Compound;
    let c = Context::new();
    let mut e = c.number(Number::Float(crate::number::Float::new(0.25).unwrap()));
    for levels in 1..=9000 {
        e = c.intern(Node::Compound(Compound::Tuple, vec![e].into()));
        if [200, 9000].contains(&levels) {
            assert_eq!(node_count(&e), 0.5 + f64::from(levels));
        }
    }
}

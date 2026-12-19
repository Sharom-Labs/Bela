use crate::Func;
use crate::expr::{Context, Expr};
#[allow(unused_imports)]
use crate::prelude::*;

/// Wherever the rejection is taken, `trig_split` answers `None`
/// without raising, for both `TR9` and `TR10i`, over products of
/// coefficients, symbols, cos, sin, square roots and powers.
#[test]
fn rejection_only_where_trig_split_fails() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("trig_filter_x"), c.symbol("trig_filter_y"));
    let half = c.div_(&c.int(1), &c.int(2));
    let atoms: Vec<Expr> = vec![
        c.func_(Func::Cos, vec![x.clone()]),
        c.func_(Func::Sin, vec![x.clone()]),
        c.func_(Func::Cos, vec![y.clone()]),
        c.func_(Func::Sin, vec![y.clone()]),
        c.pow_(&c.func_(Func::Cos, vec![x.clone()]), &c.int(2)),
        c.pow_(&c.int(3), &half),
        c.pow_(&c.int(2), &half),
        c.pow_(&x, &half),
        x.clone(),
        y.clone(),
        c.int(-2),
        c.int(3),
    ];
    let mut state = 5_u64;
    let mut next = |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let term = |next: &mut dyn FnMut(u64) -> u64| {
        let k = next(4) as usize;
        c.mul_(
            (0..k)
                .map(|_| atoms[next(atoms.len() as u64) as usize].clone())
                .collect(),
        )
    };
    let (mut taken, mut matched) = (0, 0);
    for _ in 0..3000 {
        let (a, b) = (term(&mut next), term(&mut next));
        for two in [false, true] {
            let full = c.trig_split(&a, &b, two);
            if c.trig_split_cannot_match(&a, &b) {
                taken += 1;
                assert!(matches!(full, Ok(None)), "{a:?} {b:?} {two}");
            } else if matches!(full, Ok(Some(_))) {
                matched += 1;
            }
        }
    }
    assert!(taken > 1000 && matched > 10, "{taken} {matched}");
}

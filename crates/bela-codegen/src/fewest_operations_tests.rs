use super::*;
use crate::cse::{forget, remembered};
use bela_core::Func;

/// `a` and `b` are cheap to share in one form each.
#[test]
fn the_cheaper_matrix_and_its_cse_are_kept() {
    let c = Context::new();
    let [x, y] = ["x", "y"].map(|name| c.symbol(name));
    let sum = c.add_(vec![x.clone(), y.clone()]);
    let sin = c.func_(Func::Sin, vec![sum]);
    let shared = Matrix::new(1, 2, vec![sin.clone(), sin]);
    let cos = |v| c.func_(Func::Cos, vec![v]);
    let apart = Matrix::new(1, 2, vec![cos(c.add_(vec![x.clone(), c.one()])), cos(y)]);
    for (normal, other) in [(&shared, &apart), (&apart, &shared)] {
        let kept = cheaper(&c, normal.clone(), other.clone()).unwrap();
        assert_eq!(kept.data, shared.data);
        let root = c.tuple(&shared.data).unwrap();
        let known = remembered(std::slice::from_ref(&root)).expect("the last cse");
        let fresh = cse(&[root.clone()], "x").unwrap();
        assert_eq!(known.replacements, fresh.replacements);
        assert_eq!(known.reduced, fresh.reduced);
        assert!(remembered(&[c.tuple(&apart.data).unwrap()]).is_none());
        assert!(remembered(&[root.clone(), x.clone()]).is_none());
        forget();
        assert!(remembered(&[root]).is_none());
    }
}

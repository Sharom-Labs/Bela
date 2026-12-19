use crate::expr::{Context, Func};

/// `Mul._combine_inverse` still cancels quotients of negated sums
/// (also inside functions) and keeps other symbolic quotients.
#[test]
fn signsimp_only_where_it_can_cancel() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let a = c.sub_(&x, &y);
    let b = c.sub_(&y, &x);
    assert_eq!(c.mul_combine_inverse(&a, &b), c.int(-1));
    let sa = c.func_(Func::Sin, vec![a.clone()]);
    let sb = c.func_(Func::Sin, vec![b.clone()]);
    assert_eq!(c.mul_combine_inverse(&sa, &sb), c.int(-1));
    let s = c.add_(vec![x.clone(), y.clone()]);
    assert_eq!(c.mul_combine_inverse(&s, &a), c.div_(&s, &a));
    assert_eq!(c.mul_combine_inverse(&x, &y), c.div_(&x, &y));
}

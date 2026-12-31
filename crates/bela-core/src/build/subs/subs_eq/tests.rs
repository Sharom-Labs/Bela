use crate::Context;

#[test]
fn subs_equal_up_to_variable_names() {
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let zero = c.zero();
    let sx = c
        .subs_node(&x, std::slice::from_ref(&x), std::slice::from_ref(&zero))
        .unwrap();
    let sy = c
        .subs_node(&y, std::slice::from_ref(&y), std::slice::from_ref(&zero))
        .unwrap();
    assert_eq!(sx, sy);
    assert_eq!(sx.structural_hash(), sy.structural_hash());
    // distinct objects, with their own arguments
    assert_ne!(sx.args()[0], sy.args()[0]);
    // and so are expressions containing them
    let two = c.int(2);
    assert_eq!(&sx * &two, &sy * &two);
    // a variable the expression doesn't have keeps its name
    let a = c
        .subs_node(&y, std::slice::from_ref(&x), std::slice::from_ref(&zero))
        .unwrap();
    let b = c.subs_node(&y, &[z], &[zero]).unwrap();
    assert_ne!(a, b);
}

#[test]
fn a_name_is_not_a_point() {
    // `f(x, y)` at `x = 0, y = 1`, and `f(x, _1)` at `x = 0` with a symbol `_1`.
    let c = Context::new();
    let (x, y, name) = (c.symbol("x"), c.symbol("y"), c.symbol("_1"));
    let f = |b: &crate::Expr| c.pow(&x, b).unwrap();
    let both = c.subs_node(&f(&y), &[x.clone(), y.clone()], &[c.zero(), c.one()]);
    let one = c.subs_node(&f(&name), std::slice::from_ref(&x), &[c.zero()]);
    let (both, one) = (both.unwrap(), one.unwrap());
    assert_ne!(both, one);
    assert_ne!(
        crate::order::compare(&both, &one),
        std::cmp::Ordering::Equal
    );
}

/// `e = e + sin(e)` repeated: a few nodes per step, a written-out tree
/// that doubles at each.
fn shared(c: &Context, start: &crate::Expr, depth: usize) -> crate::Expr {
    let mut e = start.clone();
    for _ in 0..depth {
        let s = c.func(crate::Func::Sin, std::slice::from_ref(&e)).unwrap();
        e = c.add([e, s]).unwrap();
    }
    e
}

#[test]
fn subs_at_a_large_shared_point_is_equal_exactly_by_its_point() {
    // A point far too large to print (2**40 nodes written out) still
    // gives SymPy's equality: up to variable names, and only at the same
    // point.
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let p = shared(&c, &z, 40);
    let q = shared(&c, &c.symbol("w"), 40);
    let at = |e: &crate::Expr, v: &crate::Expr, p: &crate::Expr| {
        c.subs_node(e, std::slice::from_ref(v), std::slice::from_ref(p))
            .unwrap()
    };
    let cos = |v: &crate::Expr| c.func(crate::Func::Cos, std::slice::from_ref(v)).unwrap();
    assert_eq!(at(&cos(&x), &x, &p), at(&cos(&y), &y, &p));
    assert_ne!(at(&cos(&x), &x, &p), at(&cos(&x), &x, &q));
    assert_ne!(
        at(&cos(&x), &x, &p),
        at(
            &c.func(crate::Func::Sin, std::slice::from_ref(&x)).unwrap(),
            &x,
            &p
        )
    );
}

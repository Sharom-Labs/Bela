use super::*;
fn idx(c: &Context, name: &str, n: Option<Expr>) -> Expr {
    let mut args = vec![c.symbol_with(name, &[(Fact::Integer, true)]).unwrap()];
    args.extend(n);
    construct(c, Kind::Idx, args, vec![]).unwrap()
}
fn base(c: &Context, name: &str) -> Expr {
    construct(c, Kind::Base, vec![c.symbol(name)], vec![]).unwrap()
}
fn at(c: &Context, b: &Expr, indices: &[Expr]) -> Expr {
    let mut args = vec![b.clone()];
    args.extend_from_slice(indices);
    construct(c, Kind::Indexed, args, vec![]).unwrap()
}
#[test]
fn constructors_shapes_and_identity() {
    let c = Context::new();
    let n = c.symbol("n");
    let i = idx(&c, "i", Some(n.clone()));
    let b = base(&c, "A");
    let e = at(&c, &b, std::slice::from_ref(&i));
    assert_eq!(
        shape(&e).unwrap(),
        Some(c.tuple(std::slice::from_ref(&n)).unwrap())
    );
    assert_eq!(e, at(&c, &b, std::slice::from_ref(&i)));
    assert_eq!(c.rebuild(e.node(), e.args().to_vec()).unwrap(), e);
    assert_eq!(c.free_symbols(&i), [i.clone()].into_iter().collect());
    assert!(c.free_symbols(&e).contains(&e));
    let shaped = construct(
        &c,
        Kind::Base,
        vec![c.symbol("A"), c.tuple(&[c.integer(9)]).unwrap()],
        vec![],
    )
    .unwrap();
    assert_eq!(
        shape(&at(&c, &shaped, &[i])).unwrap(),
        Some(c.tuple(&[c.integer(9)]).unwrap())
    );
    assert!(matches!(check_rank(&shaped, 2), Err(Error::TensorIndex(_))));
}
#[test]
fn concrete_labels_and_unknown_bounds() {
    let c = Context::new();
    let two = c.integer(2);
    assert_eq!(
        construct(&c, Kind::Idx, vec![two.clone()], vec![]).unwrap(),
        two
    );
    assert!(matches!(
        construct(&c, Kind::Idx, vec![c.symbol("x")], vec![]),
        Err(Error::Type(_) | Error::RelationalTruth(_))
    ));
    let n = c.symbol("n");
    let i = idx(&c, "i", Some(n));
    assert_eq!(ask(&i, Fact::Integer), Some(true));
    assert_eq!(ask(&i.args()[1].args()[1], Fact::Integer), None);
    assert_eq!(
        shape(&at(&c, &base(&c, "a"), &[idx(&c, "q", None)])).unwrap_err(),
        Error::TensorIndex("\nRange is not defined for all indices in: a[q]".into())
    );
}
#[test]
fn shape_and_invalid_bound_substitution() {
    let c = Context::new();
    let n = c.symbol("n");
    let i = idx(&c, "i", Some(n.clone()));
    assert_eq!(
        c.subs(&i, &n, &c.integer(3)).unwrap(),
        idx(&c, "i", Some(c.integer(3)))
    );
    let bad = c.rational(3, 2).unwrap();
    let r = c.subs(&i, &n, &bad);
    let deferred = crate::take_deferred_error();
    assert!(r.is_err() || matches!(deferred, Some(Error::Type(_) | Error::RelationalTruth(_))));
}
#[test]
fn inherited_facts_and_noncommutative_order() {
    let c = Context::new();
    let i = idx(&c, "i", None);
    let b = construct(
        &c,
        Kind::Base,
        vec![c.symbol("A")],
        vec![(Fact::Positive, true)],
    )
    .unwrap();
    let e = at(&c, &b, std::slice::from_ref(&i));
    assert_eq!(ask(&e, Fact::Real), Some(true));
    assert_eq!(ask(&e, Fact::Integer), None);
    let a = construct(
        &c,
        Kind::Base,
        vec![c.symbol("A")],
        vec![(Fact::Commutative, false)],
    )
    .unwrap();
    let b = construct(
        &c,
        Kind::Base,
        vec![c.symbol("B")],
        vec![(Fact::Commutative, false)],
    )
    .unwrap();
    let x = at(&c, &a, std::slice::from_ref(&i));
    let y = at(&c, &b, &[i]);
    assert_ne!(
        c.mul([x.clone(), y.clone()]).unwrap(),
        c.mul([y, x]).unwrap()
    );
}

#[test]
fn native_printers_and_bound_comparisons() {
    let c = Context::new();
    let i = idx(&c, "i", Some(c.integer(5)));
    let e = at(&c, &base(&c, "A"), std::slice::from_ref(&i));
    assert_eq!(e.to_string(), "A[i]");
    assert!(crate::display::srepr(&e).starts_with("Indexed(IndexedBase(Symbol('A')), Idx("));
    assert_eq!(is_ge(&c.integer(5), &i), Some(true));
    assert_eq!(is_ge(&i, &c.integer(5)), Some(false));
}

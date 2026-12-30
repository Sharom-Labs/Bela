use super::*;
use crate::assume::Fact;

const PLENTY: u64 = 1 << 20;

fn sum(c: &Context, args: &[&Expr], standard: bool) -> Expr {
    let args = args.iter().map(|e| (*e).clone()).collect();
    c.stored_assoc(false, args, standard, &mut PLENTY.clone())
        .unwrap()
}

fn product(c: &Context, args: &[&Expr], standard: bool) -> Expr {
    let args = args.iter().map(|e| (*e).clone()).collect();
    c.stored_assoc(true, args, standard, &mut PLENTY.clone())
        .unwrap()
}

fn noncommutative(c: &Context, name: &str) -> Expr {
    c.symbol_with(name, &[(Fact::Commutative, false)]).unwrap()
}

#[test]
fn standard_order_is_the_readers_whatever_the_order_given() {
    let c = Context::new();
    let (x, y, two) = (c.symbol("x"), c.symbol("y"), c.int(2));
    let fresh = c.add([x.clone(), y.clone(), two.clone()]).unwrap();
    for args in [[&x, &y, &two], [&two, &y, &x], [&y, &two, &x]] {
        assert_eq!(sum(&c, &args, true).id(), fresh.id());
    }
    // Nothing is evaluated.
    assert_eq!(sum(&c, &[&two, &two], true).args().len(), 2);
}

#[test]
fn a_held_order_is_kept_unless_it_is_the_standard_one() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let fresh = c.add([x.clone(), y.clone()]).unwrap();
    assert_eq!(sum(&c, &[&x, &y], false).id(), fresh.id());
    let held = sum(&c, &[&y, &x], false);
    assert_ne!(held, fresh);
    let same = c.add_unevaluated(vec![y.clone(), x.clone()]).unwrap();
    assert_eq!(held.id(), same.id());
    // Without steps the question stays open, and the order as given.
    let e = c.stored_assoc(false, vec![x, y], false, &mut 0).unwrap();
    assert!(e.is_ordered());
}

#[test]
fn every_held_order_agrees_with_the_constructor() {
    let c = Context::new();
    let n = noncommutative(&c, "n");
    let m = noncommutative(&c, "m");
    let x = c.symbol("x");
    let half = c.rational(1, 2).unwrap();
    let sine = c.func(Func::Sin, &[x.clone()]).unwrap();
    let power = c.raw_pow(&x, &half);
    // Two wild symbols that `Basic.compare` can't tell apart.
    let wild = |e: &Expr| c.wild("w", &[], vec![e.clone()], vec![]).unwrap();
    let (v, w) = (wild(&x), wild(&half));
    let all = [&n, &m, &x, &half, &sine, &power, &v, &w];
    for a in all {
        for b in all {
            for d in all {
                let args = vec![a.clone(), b.clone(), d.clone()];
                let held = c.add_unevaluated(args.clone()).unwrap();
                assert_eq!(sum(&c, &[a, b, d], false), held);
                let held = c.mul_unevaluated(args).unwrap();
                assert_eq!(product(&c, &[a, b, d], false), held);
            }
        }
    }
}

#[test]
fn commutativity_is_what_evaluation_records() {
    let c = Context::new();
    let x = c.symbol("x");
    let n = noncommutative(&c, "n");
    assert!(crate::assume::commutes(&sum(&c, &[&x, &c.one()], true)));
    let e = product(&c, &[&n, &x], true);
    assert!(!crate::assume::commutes(&e));
    let held = c.intern(Node::Compound(Compound::UnevaluatedExpr, [x].into()));
    let e = product(&c, &[&held, &c.int(2)], true);
    let slot = crate::assume::ask(&e, Fact::Commutative);
    assert_eq!(slot, Some(false));
}

#[test]
fn shared_parts_are_not_walked_as_trees() {
    let c = Context::new();
    let (x, n) = (c.symbol("x"), noncommutative(&c, "n"));
    let mut e = n.clone();
    for _ in 0..500 {
        let p = product(&c, &[&x, &e], true);
        let q = product(&c, &[&e, &n], true);
        e = sum(&c, &[&p, &q], true);
    }
    assert!(!crate::assume::commutes(&e));
    // Two values that `Basic.compare` finds equal at every leaf.
    let f = crate::function::FunctionHead::undefined("f", &[]).unwrap();
    let nest = |exclude: &Expr| {
        let w = c.wild("w", &[], vec![exclude.clone()], vec![]).unwrap();
        (0..200).fold(w, |e, _| c.apply_unevaluated(&f, &[e.clone(), e]).unwrap())
    };
    let (a, b) = (nest(&x), nest(&n));
    let mut steps = PLENTY;
    let held = c
        .stored_assoc(false, vec![a, b], false, &mut steps)
        .unwrap();
    assert!(held.is_ordered());
    assert_eq!(steps, 0);
}

#[test]
fn too_few_arguments_and_foreign_ones_are_refused() {
    let (c, other) = (Context::new(), Context::new());
    let x = c.symbol("x");
    assert!(
        c.stored_assoc(false, vec![x.clone()], true, &mut 9)
            .is_err()
    );
    let foreign = vec![x, other.symbol("y")];
    assert!(c.stored_assoc(false, foreign, true, &mut 9).is_err());
}

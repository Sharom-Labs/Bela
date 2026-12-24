use super::*;

#[test]
fn interning_shares_and_frees() {
    let ctx = Context::new();
    let x = ctx.new_symbol("x");
    let x2 = ctx.new_symbol("x");
    assert_eq!(x, x2);
    assert_eq!(x.id(), x2.id());
    assert_ne!(x, ctx.new_symbol("y"));
    assert_eq!(ctx.len(), 1);
    drop((x, x2));
    assert_eq!(ctx.len(), 0);
}

#[test]
fn associative_instance_slots_preserve_structural_equality() {
    use crate::assume::{Fact, ask};
    let ctx = Context::new();
    let args = vec![ctx.new_symbol("x"), ctx.new_symbol("y")];
    for mul in [false, true] {
        let comm = ctx
            .assoc_from_args(None, args.clone(), mul, Some(true))
            .unwrap();
        let nc = ctx
            .assoc_from_args(None, args.clone(), mul, Some(false))
            .unwrap();
        assert_ne!(comm.id(), nc.id());
        assert_eq!(comm, nc);
        assert_eq!(comm.structural_hash(), nc.structural_hash());
        assert_eq!(ask(&comm, Fact::Commutative), Some(true));
        assert_eq!(ask(&nc, Fact::Commutative), Some(false));
        assert!(!comm.maybe_nc() && nc.maybe_nc());
    }
}

#[test]
fn contexts_are_separate() {
    let (a, b) = (Context::new(), Context::new());
    let (xa, xb) = (a.new_symbol("x"), b.new_symbol("x"));
    assert_ne!(xa, xb);
    assert!(a.owns(&xa) && !a.owns(&xb));
    assert_eq!(xa.structural_hash(), xb.structural_hash());
}

#[test]
fn deep_chain_drops_without_overflow() {
    let ctx = Context::new();
    let mut e = ctx.new_symbol("x");
    for _ in 0..1_000_000 {
        e = ctx.intern(Node::Func(Func::Sin, Box::new([e])));
    }
    assert_eq!(ctx.len(), 1_000_001);
    drop(e);
    assert_eq!(ctx.len(), 0);
}

#[test]
fn deep_chain_in_a_thread_local_drops_at_thread_exit() {
    use std::cell::RefCell;
    thread_local! {
        static KEPT: RefCell<Vec<Expr>> = const { RefCell::new(Vec::new()) };
    }
    let ctx = Context::new();
    let own = ctx.clone();
    std::thread::spawn(move || {
        // Before the first expression is dropped, so that the thread's queue
        // of drops goes first.
        KEPT.with_borrow_mut(|kept| kept.reserve(1));
        let mut e = own.new_symbol("x");
        for _ in 0..100_000 {
            e = own.intern(Node::Func(Func::Sin, Box::new([e])));
        }
        KEPT.with_borrow_mut(|kept| kept.push(e));
    })
    .join()
    .unwrap();
    assert_eq!(ctx.len(), 0);
}

#[test]
fn given_assumptions_make_equal_distinct_nodes() {
    use crate::assume::Fact::{Complex, Finite};
    let ctx = Context::new();
    let a = ctx.symbol_with("c", &[(Complex, true), (Finite, true)]);
    let b = ctx.symbol_with("c", &[(Complex, true)]);
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_eq!(a, b);
    assert_ne!(a.id(), b.id());
    assert_eq!(a.structural_hash(), b.structural_hash());
    assert_eq!(a.cmp(&b), Ordering::Equal);
    assert_eq!(
        ctx.symbol_with("c", &[(Complex, true)]).unwrap().id(),
        b.id()
    );
    let one = ctx.integer(1i64);
    let fa = ctx.intern(Node::Func(Func::Sin, Box::new([a.clone()])));
    let fb = ctx.intern(Node::Func(Func::Sin, Box::new([b.clone()])));
    assert_eq!(fa, fb);
    assert_ne!(fa.id(), fb.id());
    assert_eq!(fb.args()[0].id(), b.id());
    // The first node of a class is its representative; dropping it
    // first keeps equality.
    drop(a);
    assert_eq!(fa, fb);
    let ga = ctx.intern(Node::Pow([fa.clone(), one.clone()]));
    let gb = ctx.intern(Node::Pow([fb.clone(), one]));
    assert_eq!(ga, gb);
    assert_ne!(ga.id(), gb.id());
    drop((fa, fb, ga, gb, b));
    assert_eq!(ctx.len(), 0);
}

#[test]
fn context_outlives_its_handle() {
    let x = Context::new().new_symbol("x");
    assert_eq!(x.context().len(), 1);
}

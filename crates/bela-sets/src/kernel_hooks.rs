//! Installed kernel-facing set protocols.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::{Compound, Context, Func};

fn context() -> Context {
    super::install();
    Context::new()
}

#[test]
fn rebuild_alias_and_lazy_iteration() {
    crate::test_support::install_subsystems();
    let c = context();
    let interval = c.interval(&c.neg_oo(), &c.oo(), true, true).unwrap();
    assert!(c.set_eq(&c.reals(), &interval));
    crate::python_hash::with_fixed_string_hash(|| {
        let hash = crate::python_hash::structural_hash(&c.reals());
        assert!(hash.is_some());
        assert_eq!(hash, crate::python_hash::structural_hash(&interval));
    });
    let rebuilt = c
        .set_rebuild(Compound::FiniteSet, vec![c.one(), c.zero(), c.one()])
        .unwrap();
    assert_eq!(c.elements(&rebuilt), &[c.zero(), c.one()]);
    assert_eq!(
        c.set_first(&c.set_singleton(Compound::Naturals)).unwrap(),
        Some(c.one())
    );
    let range = c
        .range_new(&[c.integer(3), c.integer(10), c.integer(2)])
        .unwrap();
    assert_eq!(c.range_getitem(&range, -1).unwrap(), c.integer(9));
}

#[test]
fn condition_binding_and_optional_eval() {
    crate::test_support::install_subsystems();
    let c = context();
    let x = c.symbol("x");
    let condition = c
        .relational(Compound::StrictGreaterThan, &x, &c.zero())
        .unwrap();
    let set = c.condition_set(&x, &condition, &c.reals()).unwrap();
    assert!(!c.free_symbols(&set).contains(&x));
    assert_eq!(c.func(Func::Sin, &[c.zero()]).unwrap(), c.zero());
    let singleton = c.finite_set(vec![c.zero()], true).unwrap();
    let expr = c.setexpr_new(&singleton).unwrap();
    assert_eq!(
        c.setexpr_eval_class(&expr, Func::Sin).unwrap(),
        c.setexpr_new(&singleton).unwrap()
    );
}

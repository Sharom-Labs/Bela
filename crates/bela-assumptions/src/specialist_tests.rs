use super::*;
use crate::assume::Fact;
use crate::{Context, Func};

#[test]
fn elementary_and_old_fact_queries_do_not_require_new_style_ask() {
    crate::test_support::install_subsystems();
    install_old_facts();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let e = c.func_(Func::Exp, vec![x]);
    assert_eq!(crate::assume::facts(&e).positive(), Some(true));
}

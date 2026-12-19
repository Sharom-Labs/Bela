//! logic object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn knowledge_base_state_is_shared_and_queries_use_native_sat() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = Value::expression(c.symbol("A"));
    let b = Value::expression(c.symbol("B"));
    let kb = call(&c, "PropKB", &[], &[]).unwrap();
    let alias = kb.clone();
    let implication = call(&c, "Implies", &[a.clone(), b.clone()], &[]).unwrap();
    method(&c, &kb, "tell", &[implication], &[]).unwrap();
    method(&c, &alias, "tell", std::slice::from_ref(&a), &[]).unwrap();
    method(&c, &alias, "tell", std::slice::from_ref(&a), &[]).unwrap();
    assert!(matches!(method(&c,&kb,"clauses",&[],&[]).unwrap(),Value::List(v) if v.len()==2));
    assert!(matches!(
        method(&c, &kb, "ask", std::slice::from_ref(&b), &[]).unwrap(),
        Value::Bool(true)
    ));
    method(&c, &alias, "retract", &[a], &[]).unwrap();
    assert!(matches!(
        method(&c, &kb, "ask", &[b], &[]).unwrap(),
        Value::Bool(false)
    ));
    let foreign = Context::new();
    assert!(matches!(
        method(&foreign, &kb, "tell", &[Value::Bool(false)], &[]),
        Err(Error::ContextMismatch)
    ));
    let base = call(&c, "KB", &[], &[]).unwrap();
    assert!(
        matches!(method(&c,&base,"tell",&[Value::Bool(true)],&[]),Err(Error::NotImplemented(s)) if s.is_empty())
    );
}

#[test]
fn relational_aliases_match_canonical_native_constructors() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let args = [Value::Expr(c.symbol("x")), Value::Int(0)];
    for (alias, canonical) in [
        ("Eq", "Equality"),
        ("Ne", "Unequality"),
        ("Lt", "StrictLessThan"),
        ("Le", "LessThan"),
        ("Gt", "StrictGreaterThan"),
        ("Ge", "GreaterThan"),
    ] {
        let a = to_expr(&c, &call(&c, alias, &args, &[]).unwrap()).unwrap();
        let b = to_expr(&c, &call(&c, canonical, &args, &[]).unwrap()).unwrap();
        assert_eq!(a, b);
    }
}

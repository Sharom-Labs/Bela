//! Engine-only certificates for master #28842.
use bela_core::Context;

#[test]
fn dontcare_reaches_literal_and_normal_form_minimization() {
    bela_logic::install();
    let c = Context::new();
    let a = c.symbol("A");
    let b = c.symbol("B");
    let not_a = c.not(&a).unwrap();
    let disjunction = c.and_or(false, vec![a.clone(), b.clone()]).unwrap();
    for form in [None, Some(false), Some(true)] {
        for deep in [false, true] {
            assert_eq!(
                c.simplify_logic(&a, form, deep, false, Some(&not_a))
                    .unwrap(),
                c.boolean(true)
            );
            assert_eq!(
                c.simplify_logic(&disjunction, form, deep, false, Some(&a))
                    .unwrap(),
                b
            );
        }
    }
    assert_eq!(c.simplify_logic(&a, None, true, false, None).unwrap(), a);
}

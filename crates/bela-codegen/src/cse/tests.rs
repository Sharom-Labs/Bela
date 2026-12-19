use super::*;
use bela_core::Context;
use bela_core::hash::ExprMap;
use bela_core::subs::xreplace;

#[test]
fn replaces_shared_nodes_and_back_substitutes() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, x0) = (c.symbol("x"), c.symbol("x0"));
    let s = (&x + &x0).sin();
    let roots = [&s * &x, s.powi(2) + &s];
    let r = cse(&roots, "x").unwrap();
    assert_eq!(r.replacements.len(), 1);
    // "x0" is taken by an input, so the new symbol is x1.
    assert_eq!(r.replacements[0].0, c.symbol("x1"));
    assert_eq!(r.replacements[0].1, s);
    // Substituting back recovers the originals.
    let mut back = r.reduced.clone();
    for (sym, val) in r.replacements.iter().rev() {
        let map: ExprMap<Expr> = [(sym.clone(), val.clone())].into_iter().collect();
        back = xreplace(&back, &map).unwrap();
    }
    assert_eq!(back, roots);
}

#[test]
fn shared_argument_subsets_of_sums() {
    crate::test_support::install_subsystems();
    // cse([x + y + z, sin(x + y)]) == ([(x0, x + y)], [x0 + z, sin(x0)])
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let roots = [&x + &y + &z, (&x + &y).sin()];
    let r = cse(&roots, "x").unwrap();
    let x0 = c.symbol("x0");
    assert_eq!(r.replacements, vec![(x0.clone(), &x + &y)]);
    assert_eq!(r.reduced, vec![&x0 + &z, x0.sin()]);
}

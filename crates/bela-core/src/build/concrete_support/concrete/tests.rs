use crate::Context;
use crate::assume::Fact;

fn setup() -> (Context, crate::Expr, crate::Expr) {
    let c = Context::new();
    let i = c.symbol_with("i", &[(Fact::Integer, true)]).unwrap();
    let n = c.symbol_with("n", &[(Fact::Integer, true)]).unwrap();
    (c, i, n)
}

// Sum.doit and Product.doit of these are tested in `crate::concrete`
// (the summation subsystem registers them).

#[test]
fn bound_variables() {
    let (c, i, n) = setup();
    let one = c.one();
    let s = c.sum1(&i, &i, &one, &n).unwrap();
    let fs = c.free_symbols(&s);
    assert!(fs.contains(&n) && !fs.contains(&i));
    // subs of the bound variable leaves the sum alone
    assert_eq!(c.subs(&s, &i, &c.int(5)).unwrap(), s);
    assert_eq!(s.to_string(), "Sum(i, (i, 1, n))");
}

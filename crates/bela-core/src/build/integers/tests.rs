use crate::{Context, Expr, Func, Special};

fn s(e: &Expr) -> String {
    e.to_string()
}

#[test]
fn rounding() {
    let c = Context::new();
    let x = c.symbol("x");
    let f = |func, e: &Expr| c.func(func, std::slice::from_ref(e)).unwrap();
    let pi = c.special(Special::Pi);
    let sqrt2 = c.sqrt(&c.integer(2)).unwrap();
    assert_eq!(s(&f(Func::Floor, &c.rational(-7, 2).unwrap())), "-4");
    assert_eq!(s(&f(Func::Ceiling, &(&pi + &sqrt2))), "5");
    assert_eq!(s(&f(Func::Floor, &(&x + 3))), "floor(x) + 3");
    assert_eq!(s(&f(Func::Frac, &c.rational(-4, 3).unwrap())), "2/3");
    let i = c.special(Special::ImaginaryUnit);
    assert_eq!(s(&f(Func::Floor, &(&pi * &i + 2))), "2 + 3*I");
}

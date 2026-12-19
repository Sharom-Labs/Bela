use crate::{Context, Error, Expr, Func, Node, Special};

fn setup() -> (Context, Expr, Expr) {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    (c, x, y)
}

fn s(e: &Expr) -> String {
    e.to_string()
}

#[test]
fn sums_and_products_collect() {
    let (c, x, y) = setup();
    assert_eq!(&x + &y, &y + &x);
    assert_eq!(&x + &x, &x * 2);
    assert_eq!(&x * 2 + &x * 3, &x * 5);
    assert_eq!(&x - &x, c.zero());
    assert_eq!(&x * &x, x.powi(2));
    assert_eq!(x.powi(2) * x.powi(3), x.powi(5));
    assert_eq!(&x / &x, c.one());
    assert_eq!(c.add([]).unwrap(), c.zero());
    assert_eq!(c.mul([]).unwrap(), c.one());
}

#[test]
fn numbers_distribute_over_sums_in_two_factor_products() {
    let (c, x, y) = setup();
    let sum = &x + &y;
    assert_eq!(s(&(&sum * 2)), "2*x + 2*y");
    assert_eq!(s(&-(&x - &y)), "-x + y");
    // Three factors: no distribution.
    assert_eq!(s(&(&sum * &y * 2)), "2*y*(x + y)");
    assert!(matches!((&sum * &y * 2).node(), Node::Mul(_)));
    let _ = c;
}

#[test]
fn powers_of_numbers() {
    let (c, _, _) = setup();
    let i = |v| c.integer(v);
    let r = |p, q| c.rational(p, q).unwrap();
    let sq = |e: &Expr| c.sqrt(e).unwrap();
    assert_eq!(s(&sq(&i(12))), "2*sqrt(3)");
    assert_eq!(s(&sq(&i(-4))), "2*I");
    assert_eq!(s(&c.pow(&i(-8), &r(1, 3)).unwrap()), "2*(-1)**(1/3)");
    assert_eq!(s(&sq(&r(3, 4))), "sqrt(3)/2");
    assert_eq!(s(&(sq(&i(2)) * sq(&i(6)))), "2*sqrt(3)");
    assert_eq!(c.pow(&i(2), &i(10)).unwrap(), i(1024));
    assert_eq!(
        c.pow(&i(0), &i(-1)).unwrap(),
        c.special(Special::ComplexInfinity)
    );
    let im = c.special(Special::ImaginaryUnit);
    assert_eq!(c.pow(&im, &i(2)).unwrap(), i(-1));
    assert_eq!(s(&sq(&(&im * 8))), "2*(1 + I)");
}

#[test]
fn function_evaluation() {
    let (c, x, y) = setup();
    let f = |func, e: &Expr| c.func(func, std::slice::from_ref(e)).unwrap();
    let pi = c.special(Special::Pi);
    assert_eq!(f(Func::Sin, &c.zero()), c.zero());
    assert_eq!(f(Func::Sin, &-&x), -f(Func::Sin, &x));
    assert_eq!(f(Func::Cos, &-&x), f(Func::Cos, &x));
    assert_eq!(s(&f(Func::Sin, &(&y - &x))), "-sin(x - y)");
    assert_eq!(s(&f(Func::Cos, &(&pi / 8))), "sqrt(sqrt(2)/4 + 1/2)");
    assert_eq!(s(&f(Func::Acos, &c.rational(1, 2).unwrap())), "pi/3");
    assert_eq!(f(Func::Exp, &f(Func::Log, &x)), x);
    assert_eq!(s(&f(Func::Abs, &(&x * (1 - &y)))), "Abs(x*(y - 1))");
    assert_eq!(s(&f(Func::Log, &c.integer(-2))), "log(2) + I*pi");
    assert!(matches!(c.func(Func::Sin, &[]), Err(Error::Arity { .. })));
}

#[test]
fn special_values() {
    let (c, x, _) = setup();
    let zoo = c.special(Special::ComplexInfinity);
    let nan = c.special(Special::NaN);
    assert_eq!(c.mul([zoo.clone(), c.zero()]).unwrap(), nan);
    assert_eq!(&zoo + &zoo, nan);
    assert_eq!(&zoo + 1, zoo);
    assert_eq!(c.float(f64::NAN), nan);
    assert_eq!(c.float(f64::INFINITY), c.special(Special::Infinity));
    assert_eq!(s(&(&zoo * (&x + 1))), "zoo*(x + 1)");
}

#[test]
fn context_mismatch_is_an_error() {
    let (c, x, _) = setup();
    let other = Context::new().symbol("x");
    assert_eq!(
        c.add([x.clone(), other.clone()]),
        Err(Error::ContextMismatch)
    );
    assert_eq!(c.import(&other).unwrap(), x);
}

#[test]
fn no_flatten_option_keeps_nesting() {
    let c = Context::with_options(crate::Options { flatten: false });
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let xy = c.add([x, y]).unwrap();
    let e = c.add([xy.clone(), z]).unwrap();
    assert!(matches!(e.node(), Node::Add(a) if a.len() == 2 && a.contains(&xy)));
}

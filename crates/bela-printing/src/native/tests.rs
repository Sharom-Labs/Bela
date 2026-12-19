use super::unicode;
use bela_core::function::FunctionHead;
use bela_core::{Compound, Context, Func};

fn show(f: Func, args: &[bela_core::Expr]) -> String {
    let c = Context::global();
    unicode(&c.func(f, args).expect("builds"))
}

#[test]
fn functions_print_native_names_and_argument_order() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let two = c.integer(2);
    assert_eq!(show(Func::Log, std::slice::from_ref(&x)), "ln(x)");
    assert_eq!(show(Func::Abs, std::slice::from_ref(&x)), "|x|");
    assert_eq!(
        show(Func::Besselj, &[two.clone(), x.clone()]),
        "bessel_first_kind(x, order=2)"
    );
    assert_eq!(
        show(Func::Polylog, &[two.clone(), x.clone()]),
        "polylog(x, order=2)"
    );
    assert_eq!(show(Func::Max, &[x.clone(), y.clone()]), "maximum(x, y)");
    assert_eq!(show(Func::Re, std::slice::from_ref(&x)), "Re(x)");
    assert_eq!(
        show(Func::Fresnelc, std::slice::from_ref(&x)),
        "fresnel_cosine(x)"
    );
    assert_eq!(
        show(Func::Airyaiprime, std::slice::from_ref(&x)),
        "airy_ai′(x)"
    );
    // The native default (undefined at zero) is not shown; others are.
    assert_eq!(show(Func::Heaviside, &[x.clone(), c.nan()]), "heaviside(x)");
    assert_eq!(
        show(Func::Heaviside, &[x.clone(), c.one()]),
        "heaviside(x, at_zero=1)"
    );
}

#[test]
fn rational_coefficients_divide_the_product() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let ninth = c.rational(1, 9).expect("rational");
    let angle = c.mul([ninth, c.pi()]).expect("product");
    assert_eq!(show(Func::Cos, &[angle]), "cos(π/9)");
    let x = c.symbol("x");
    let two_thirds = c
        .mul([c.rational(-2, 3).expect("rational"), x])
        .expect("product");
    assert_eq!(unicode(&two_thirds), "−2·x/3");
}

#[test]
fn derivatives_of_function_applications_use_primes() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("x");
    let f = FunctionHead::undefined("f", &[]).expect("head");
    let fx = c.apply(&f, std::slice::from_ref(&x)).expect("apply");
    let first = c
        .derivative(&fx, &[(x.clone(), c.one())], true)
        .expect("derivative");
    assert_eq!(unicode(&first), "f′(x)");
    let second = c
        .derivative(&fx, &[(x.clone(), c.integer(2))], true)
        .expect("derivative");
    assert_eq!(unicode(&second), "f″(x)");
    let at_zero = c
        .subs_node(&first, std::slice::from_ref(&x), &[c.zero()])
        .expect("subs");
    assert_eq!(unicode(&at_zero), "f′(0)");
    let or = c
        .and_or(
            false,
            vec![
                c.relational(Compound::StrictLessThan, &x, &c.zero())
                    .expect("lt"),
                c.relational(Compound::StrictLessThan, &c.one(), &x)
                    .expect("lt"),
            ],
        )
        .expect("or");
    assert!(unicode(&or).contains(" ∨ "));
}

#[test]
fn intervals_print_native_constructors() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let oo = c.special(bela_core::Special::Infinity);
    let positive = c.interval(&c.zero(), &oo, true, true).expect("interval");
    assert_eq!(unicode(&positive), "PositiveReals");
    let half_open = c
        .interval(&c.zero(), &c.one(), true, false)
        .expect("interval");
    assert_eq!(unicode(&half_open), "Interval(0, 1, left_open=True)");
}

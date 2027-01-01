#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

use bela::{Context, Expr};
use bela_core::assume::Fact;
use bela_core::{Compound, Func};
use bela_simplify::prelude::*;

fn setup() -> Context {
    bela_engine::install_all();
    Context::new()
}

fn simplified(e: &Expr) -> Expr {
    e.context()
        .simplify(e, bela_simplify::simplify::SimplifyOpts::default())
        .unwrap()
}

fn shortest(e: &Expr) -> Expr {
    let plain = simplified(e);
    bela_fullsimplify::effort::shortest(e, &plain, 2_000, &|e| Ok(simplified(e))).unwrap()
}

/// Steps that write these as polynomials in functions of smaller arguments
/// give degree 155, and take far longer than all other tests together.
#[test]
fn the_search_ignores_polynomials_of_large_degree() {
    let c = setup();
    let x = c.symbol("x");
    let function = |f, e: Expr| c.func(f, &[e]).unwrap();
    let eighths = c.div(&c.integer(125), &c.integer(8)).unwrap();
    for e in [
        function(Func::Exp, &eighths * &x),
        function(Func::Exp, eighths.clone()) * &x,
        function(Func::Exp, eighths),
        function(Func::Exp, c.integer(100)),
        function(Func::Cosh, &x + 155),
        function(Func::Cos, &x * 77 + 155),
        function(Func::Exp, c.integer(100)) + 1,
        function(Func::Exp, &x * 77) + &x,
    ] {
        assert_eq!(shortest(&e), e);
    }
}

#[test]
fn a_condition_keeps_the_point_where_it_is_false() {
    let c = setup();
    for x in [
        c.symbol("x"),
        c.symbol_with("r", &[(Fact::Real, true)]).unwrap(),
    ] {
        let relation = |k, a: &Expr, b: i64| c.relational(k, a, &c.integer(b)).unwrap();
        for (square, root, bound) in [(x.powi(2), 0, 1), ((&x - 1).powi(2), 1, 2)] {
            let point = relation(Compound::LessThan, &square, 0);
            let below = relation(Compound::StrictLessThan, &x, bound);
            let both = c.and_or(true, vec![point, below]).unwrap();
            assert_eq!(
                simplified(&c.not(&both).unwrap()),
                relation(Compound::Unequality, &x, root)
            );
        }
    }
}

#[test]
fn a_root_of_a_product_keeps_its_branch() {
    let c = setup();
    let x = c.symbol("x");
    let e = c.func(Func::Exp, &[c.one()]).unwrap();
    let third = c.div(&c.one(), &c.integer(3)).unwrap();
    let root = c.pow(&(&e - 1), &third).unwrap();
    let product = &c.func(Func::Exp, std::slice::from_ref(&x)).unwrap() * &root;
    assert_eq!(c.exptrigsimp(&product).unwrap(), product);
    assert_eq!(simplified(&product), product);
}

#[test]
fn collected_constants_keep_the_order_of_factors() {
    let c = setup();
    let matrix = |name| c.symbol_with(name, &[(Fact::Commutative, false)]).unwrap();
    let (a, b) = (matrix("A"), matrix("B"));
    let product = |factors: &[&Expr]| c.mul(factors.iter().copied().cloned()).unwrap();
    let (first, second) = (product(&[&a, &b, &a]), product(&[&b, &a, &b]));
    let sum = c.add([first.clone(), second.clone()]).unwrap();
    let doubled = c.add([&first * 2, &second * 2]).unwrap();
    let found = c.collect_const(&doubled, &[], true).unwrap();
    assert!(found.args().contains(&sum), "{found}");
}

use super::*;
use crate::Context;

/// Of several integrals that must all have an answer, the one without any comes
/// first, and the others aren't tried.
#[test]
fn the_first_integral_without_an_answer_is_the_last_one_tried() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let parse = |s| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let parts = ["x", "x**m", "x**x*(a + b*x)**n", "x**2"].map(parse);
    let hard = parts[2].clone();
    let mut tried = vec![];
    let mut value = |e: &Expr| {
        tried.push(e.clone());
        if *e == hard {
            c.integral_indef(e, &x)
        } else {
            Ok(x.clone())
        }
    };
    assert!(all_or_none(parts.to_vec(), &mut value).unwrap().is_none());
    assert_eq!(tried, [hard.clone()]);
    let easy = [parts[0].clone(), parts[1].clone(), parts[0].clone()];
    let mut tries = 0;
    let found = all_or_none(easy.to_vec(), |_| {
        tries += 1;
        Ok(x.clone())
    });
    assert_eq!((found.unwrap().unwrap().len(), tries), (2, 2));
}

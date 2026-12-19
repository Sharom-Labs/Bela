use super::*;
use bela_core::Context;
use bela_core::eval::evaluate;

#[test]
fn shared_nodes_become_temps() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let s = (&x + &y).sin();
    let p = Program::new(&[x.clone(), y.clone()], &[&s * &x, &s * &y]).unwrap();
    assert_eq!(p.temps.len(), 1);
    assert!(matches!(&p.temps[0], Code::Call(Func::Sin, _)));
    assert_eq!(
        p.flops(),
        Flops {
            add: 1,
            mul: 2,
            call: 1,
            ..Flops::default()
        }
    );
}

#[test]
fn lowers_signs_divisions_and_powers() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let inputs = [x.clone(), y.clone()];
    let p = Program::new(
        &inputs,
        &[
            &x - &y,
            &x / &y,
            x.powi(3),
            (&x + &y).sqrt(),
            -(&x * &y),
            1 / (&x * &y).sqrt(),
        ],
    )
    .unwrap();
    let f = p.flops();
    // x-y: 1 sub; x/y: 1 div; x**3: 2 mul; sqrt: 1 add + 1 sqrt;
    // -(x*y): 1 mul + 1 neg; 1/sqrt(x*y): 1 sqrt + 1 div, reusing x*y
    // (n-ary CSE finds the shared pair inside -1*x*y).
    assert_eq!(
        f,
        Flops {
            add: 1,
            sub: 1,
            mul: 3,
            div: 2,
            neg: 1,
            sqrt: 2,
            ..Flops::default()
        }
    );
    let got = p.evaluate(&[0.3, 1.7]);
    let want = [
        0.3 - 1.7,
        0.3 / 1.7,
        0.3f64.powi(3),
        2.0f64.sqrt(),
        -0.51,
        1.0 / 0.51f64.sqrt(),
    ];
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-15, "{g} vs {w}");
    }
}

#[test]
fn repeated_power_base_is_a_temp() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let p = Program::new(&[x.clone(), y.clone()], &[(&x + &y).powi(2)]).unwrap();
    assert_eq!(p.temps.len(), 1);
    assert_eq!(
        p.flops(),
        Flops {
            add: 1,
            mul: 1,
            ..Flops::default()
        }
    );
}

#[test]
fn matches_direct_evaluation() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let outs = [
        (&x * &y).sin() * x.exp() / (1 + &z * &z),
        x.pow(&y) - 3 * (&x - &z).powi(-2) + y.atan2(&z),
        ((&x + 1).sqrt() * (&y + 2).powi(5)).cos() - z.powi(7),
    ];
    let inputs = [x, y, z];
    let p = Program::new(&inputs, &outs).unwrap();
    let vals = [0.6, 1.4, -0.8];
    let got = p.evaluate(&vals);
    let want = evaluate(&outs, &|s| {
        inputs
            .iter()
            .position(|i| matches!(i.node(), Node::Symbol(t) if t == s))
            .map(|k| vals[k])
    })
    .unwrap();
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() < 1e-12 * w.abs().max(1.0), "{g} vs {w}");
    }
}

#[test]
fn rejects_unknown_symbols() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    assert!(Program::new(std::slice::from_ref(&x), &[&x + &y]).is_err());
    assert!(Program::new(&[&x + 1], std::slice::from_ref(&x)).is_err());
}

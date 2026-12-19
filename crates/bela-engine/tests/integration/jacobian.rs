use bela_codegen::{JacobianMode, jacobian};
use bela_core::{Context, eval::evaluate};
#[test]
fn forward_and_reverse_jacobians_agree() {
    bela_engine::install_all();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let z = c.symbol("z");
    let outputs = [
        (&x * &y).sin() * &z,
        x.pow(&y) + z.exp(),
        (&x + &y + &z).sqrt(),
    ];
    let inputs = [x, y, z];
    let fwd = jacobian(&outputs, &inputs, JacobianMode::Forward).unwrap();
    let rev = jacobian(&outputs, &inputs, JacobianMode::Reverse).unwrap();
    let point = |s: &bela_core::Symbol| match s.name() {
        "x" => Some(0.4),
        "y" => Some(1.1),
        "z" => Some(0.9),
        _ => None,
    };
    for (fr, rr) in fwd.iter().zip(&rev) {
        let a = evaluate(fr, &point).unwrap();
        let b = evaluate(rr, &point).unwrap();
        for (u, v) in a.iter().zip(&b) {
            assert!((u - v).abs() < 1e-12 * u.abs().max(1.0), "{u} vs {v}");
        }
    }
}

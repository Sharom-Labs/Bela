use super::*;
use bela_core::expr::Context;

fn linear(coefficients: &[i64], constant: i64, strict: bool) -> Linear {
    Linear {
        coefficients: coefficients.iter().copied().map(rational).collect(),
        constant: rational(constant),
        strict,
    }
}

#[test]
fn exact_linear_combination_and_false_proof() {
    // x < y and y <= 1 imply x < 1 (and refute x >= 1).
    let premises = [linear(&[1, -1], 0, true), linear(&[0, 1], -1, false)];
    let witness = [rational(0), rational(1)];
    let mut proof = ask_linear(&premises, &linear(&[1, 0], -1, true), &witness).unwrap();
    assert_eq!(proof.replay(), Some(true));
    assert_eq!(
        ask_linear(&premises, &linear(&[-1, 0], 1, false), &witness)
            .unwrap()
            .replay(),
        Some(false)
    );
    assert!(ask_linear(&premises, &linear(&[1, 0], 0, true), &witness).is_none());
    assert!(
        ask_linear(
            &premises,
            &linear(&[1, 0], -1, true),
            &[rational(1), rational(1)]
        )
        .is_none()
    );
    if let Trace::Linear { weights, .. } = &mut proof.0 {
        weights[0].1 = rational(-1);
    }
    assert_eq!(proof.replay(), None);
}

#[test]
fn exact_affine_parity() {
    let coefficients = [rational(2), rational(-3)];
    let residues = [None, Some(false)];
    let mut proof = ask_parity(&coefficients, &rational(1), &residues, true).unwrap();
    assert_eq!(proof.replay(), Some(true));
    assert_eq!(
        ask_parity(&coefficients, &rational(1), &residues, false)
            .unwrap()
            .replay(),
        Some(false)
    );
    assert!(ask_parity(&coefficients, &rational(1), &[None, None], true).is_none());
    assert!(
        ask_parity(
            &[rational(1) / rational(2)],
            &rational(1),
            &[Some(false)],
            true
        )
        .is_none()
    );
    if let Trace::Parity { odd, .. } = &mut proof.0 {
        *odd = !*odd;
    }
    assert_eq!(proof.replay(), None);
}

#[test]
fn requested_expression_proofs_and_near_misses() {
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let y = ctx.symbol("y");
    let unary = |pred, expr| ctx.q(pred, &[expr]);
    let fun = |f, arg| ctx.func_unevaluated(f, &[arg]).unwrap();
    let proposition = unary(Pred::Positive, fun(Func::Acos, x.clone()));
    let zero = unary(Pred::Zero, x);
    assert_eq!(
        ask(&proposition, std::slice::from_ref(&zero))
            .unwrap()
            .replay(),
        Some(true)
    );
    assert!(ask(&proposition, &[]).is_none());
    assert!(ask(&proposition, &[unary(Pred::Zero, y)]).is_none());
    assert!(ask(&proposition, &[zero.clone(), zero]).is_none());
    let trig = |arg| {
        unary(
            Pred::Zero,
            ctx.raw_add(vec![
                ctx.raw_pow(&fun(Func::Cos, ctx.int(1)), &ctx.int(2)),
                ctx.raw_pow(&fun(Func::Sin, ctx.int(arg)), &ctx.int(2)),
                ctx.int(-1),
            ]),
        )
    };
    assert_eq!(ask(&trig(1), &[]).unwrap().replay(), Some(true));
    assert!(ask(&trig(2), &[]).is_none());
}

#[test]
fn invalid_native_exit_order_does_not_retain_closed_facts() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let eq_zero = |name| {
        c.logic_unevaluated(
            bela_core::Compound::Equality,
            vec![c.symbol(name), c.zero()],
        )
        .unwrap()
    };
    let x = [eq_zero("x")];
    let y = [eq_zero("y")];
    let outer = scope::enter(&c, &x).unwrap();
    let inner = scope::enter(&c, &y).unwrap();
    assert!(scope::leave(&c, outer).is_err());
    assert_eq!(scope::ask_all(&c, &x).unwrap(), None);
    assert_eq!(scope::ask_all(&c, &y).unwrap(), Some(true));
    scope::leave(&c, inner).unwrap();
    assert_eq!(scope::ask_all(&c, &y).unwrap(), None);
}

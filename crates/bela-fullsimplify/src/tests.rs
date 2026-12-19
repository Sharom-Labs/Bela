use super::*;
use bela_core::{Context, Special};

fn pair(c: &Context, value: Expr, predicate: Expr) -> Expr {
    c.intern(Node::Compound(
        Compound::ExprCondPair,
        vec![value, predicate].into(),
    ))
}

#[test]
fn egg_never_reads_the_calibrated_clock() {
    // A frozen mock clock answers instead of quanta's global clock,
    // whose first read spins for up to 200 ms of calibration.
    let first = untimed_egg(quanta::Instant::now);
    std::thread::sleep(Duration::from_millis(2));
    assert_eq!(untimed_egg(quanta::Instant::now), first);
}

#[test]
fn repeated_arms_require_total_predicates() {
    let c = Context::new();
    let x = c.real_dummy("x");
    let predicate = c
        .relational(Compound::StrictLessThan, &x, &c.zero())
        .unwrap();
    let constant = c.integer(7);
    let fallback = pair(&c, constant.clone(), c.special(Special::True));
    let good = c.intern(Node::Func(
        Func::Piecewise,
        vec![pair(&c, constant.clone(), predicate), fallback.clone()].into(),
    ));
    let outcome = full_simplify(&good, Options::default());
    assert_eq!(outcome.value, constant);
    assert!(
        matches!(outcome.evidence, Evidence::CertifiedAtPoints(_)),
        "{outcome:?}"
    );
    let pole = c.pow(&x, &c.integer(-1)).unwrap();
    let bad_predicate = c
        .relational(Compound::StrictLessThan, &pole, &c.zero())
        .unwrap();
    let bad = c.intern(Node::Func(
        Func::Piecewise,
        vec![pair(&c, constant, bad_predicate), fallback].into(),
    ));
    assert_eq!(full_simplify(&bad, Options::default()).value, bad);
}

#[test]
fn disconnected_seed_cannot_replace_either_root() {
    let c = Context::new();
    let x = c.real_dummy("x");
    let y = c.real_dummy("y");
    let source = c.add([x, y.clone()]).unwrap();
    let disconnected = c
        .pow(&c.pow(&y, &c.integer(2)).unwrap(), &c.half())
        .unwrap();
    let result = full_simplify_seeded(
        &source,
        &source,
        &[disconnected],
        Options::default(),
        Instant::now(),
    );
    assert_eq!(result.value, source);
}

#[test]
fn closed_radical_and_budget() {
    let c = Context::new();
    let root6 = c.pow(&c.integer(6), &c.half()).unwrap();
    let base = c
        .add([c.integer(5), c.mul([c.integer(2), root6]).unwrap()])
        .unwrap();
    let input = c.pow(&base, &c.half()).unwrap();
    let expected = c
        .add([
            c.pow(&c.integer(2), &c.half()).unwrap(),
            c.pow(&c.integer(3), &c.half()).unwrap(),
        ])
        .unwrap();
    // Queueing/descheduling beyond the old 250 ms cutoff must not change
    // the denesting result at the smallest sufficient graph budget.
    let outcome = full_simplify_seeded(
        &input,
        &input,
        &[],
        Options {
            nodes: 12,
            ..Options::default()
        },
        Instant::now() - Duration::from_secs(1),
    );
    assert_eq!(outcome.value, expected);
    assert_eq!(outcome.evidence, Evidence::CertifiedAtPoints(1));
    assert_eq!(
        full_simplify(
            &input,
            Options {
                nodes: 11,
                ..Options::default()
            }
        )
        .stop,
        Stop::Budget
    );
    assert_eq!(
        full_simplify(
            &input,
            Options {
                timeout: Duration::ZERO,
                ..Options::default()
            }
        )
        .stop,
        Stop::Timeout
    );
}

use super::*;
use bela_core::Context;
fn ok(v: Verdict) {
    assert!(matches!(v, Verdict::AnalyticRemainder { .. }), "{v:?}");
}
fn bad(v: Verdict) {
    assert!(
        matches!(v, Verdict::Unknown { .. } | Verdict::Refuted { .. }),
        "{v:?}"
    );
}
#[test]
fn analytic_hunt_mutation_audit() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut count = [0; 6];
    for n in 2..=7 {
        for a in 1..=4 {
            let at = c.int(a);
            let t = &x - &at;
            for sign in [-1, 1] {
                // Held Order construction, so the audit needs no producer.
                let exp = c.intern(Node::Func(Func::Exp, vec![c.int(sign * a) * &t].into()));
                let poly = |sign: i64| {
                    c.add((0..n).map(|i| {
                        let factorial = (1..=i).product::<i64>();
                        (c.int((sign * a).pow(i as u32)) / c.int(factorial)) * t.pow(&c.int(i))
                    }))
                    .unwrap()
                };
                let p = poly(sign);
                let order = |k| {
                    c.intern(Node::Compound(
                        Compound::Order,
                        vec![
                            t.pow(&c.int(k)),
                            c.intern(Node::Compound(
                                Compound::Tuple,
                                vec![x.clone(), at.clone()].into(),
                            )),
                        ]
                        .into(),
                    ))
                };
                let hold = |a, b| c.intern(Node::Add(vec![a, b].into()));
                let good = hold(p.clone(), order(n));
                ok(check_series(&exp, &x, &at, n, &good));
                bad(check_series(
                    &exp,
                    &x,
                    &at,
                    n,
                    &hold(p.clone() + t.pow(&c.int(n - 1)), order(n)),
                ));
                count[0] += 1;
                bad(check_series(
                    &exp,
                    &x,
                    &at,
                    n,
                    &hold(p.clone(), order(n - 1)),
                ));
                count[1] += 1;
                let wrong = poly(-sign);
                bad(check_series(&exp, &x, &at, n, &hold(wrong, order(n))));
                count[2] += 1;
            }
        }
    }
    for a in 1..=170 {
        let pole = c.intern(Node::Pow([&x - c.int(a), c.int(-1)]));
        let plus = c.intern(Node::Special(Special::Infinity));
        ok(check_limit(&pole, &x, &c.int(a), "+", &plus));
        bad(check_limit(&pole, &x, &c.int(a), "-", &plus));
        count[3] += 1;
        let linear = &x + c.int(a);
        ok(check_limit(&linear, &x, &c.zero(), "+-", &c.int(a)));
        bad(check_limit(&linear, &x, &c.zero(), "+-", &c.int(a + 1)));
        count[4] += 1;
        let minus = c.intern(Node::Special(Special::NegativeInfinity));
        let linear = c.int(a) * &x;
        ok(check_limit(&linear, &x, &minus, "+", &minus));
        bad(check_limit(&linear, &x, &minus, "+", &plus));
        count[5] += 1;
    }
    assert_eq!(count, [48, 48, 48, 170, 170, 170]);
    println!(
        "analytic mutants rejected (coefficient, Order, side, pole, finite shift, wrong infinity): {count:?}"
    );
}

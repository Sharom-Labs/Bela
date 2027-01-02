//! Arithmetic of numbers can stay undone where a limit on the work ends.
use super::*;

#[test]
fn factors_where_the_work_ends() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let [x, y] = ["x", "y"].map(|name| c.symbol(name));
    let content = |n: i64| c.add_(vec![c.mul_(vec![c.int(n), x.clone()]), c.int(2 * n)]);
    let sum = c.add_(vec![
        c.mul_(vec![c.pow_(&content(6), &c.int(3)), y.clone()]),
        c.mul_(vec![
            c.int(4),
            c.pow_(&content(10), &c.int(-2)),
            c.pow_(&y, &c.int(2)),
        ]),
    ]);
    let quotient = c.div_(&y, &c.mul_(vec![c.int(7), content(15)]));
    for e in [sum, quotient] {
        for limit in 0..40 {
            // Any result will do, for the caller drops it.
            let _ = bela_par::work::limited(limit, || {
                c.factor_terms_r_run(&e, false, false, true, true)
            });
            let _ = crate::build::take_pending_error();
        }
        let whole = c.factor_terms_r_run(&e, false, false, true, true);
        assert_ne!(
            whole, e,
            "an interrupted call must not cache an unfactored result"
        );
        for (p, q) in [(1, 1), (3, 5), (-7, 2)] {
            let at = [(x.clone(), c.int(p)), (y.clone(), c.int(q))];
            let there = crate::subs::xreplace(&[c.sub_(&whole, &e)], &at.into_iter().collect());
            let there = there.unwrap().remove(0);
            assert!(there.is_zero(), "{whole}");
        }
    }
}

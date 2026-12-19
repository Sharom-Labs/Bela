use bela_core::{Context, Func};

use super::{Kind, expand, expand_report};

#[test]
fn expansion_report_replays_the_plain_result_and_accounts_for_attempts() {
    let c = Context::new();
    let x = c.symbol("x");
    for degree in 2..=5 {
        let sum = c.add([x.clone(), c.int(degree - 1)]).unwrap();
        let power = c.pow(&sum, &c.int(degree)).unwrap();
        let input = c.func(Func::Sin, &[power]).unwrap();
        let plain = expand(&input, &[(Kind::Products, None)]).unwrap();
        assert_ne!(plain, input);
        let report = expand_report(&input, &[(Kind::Products, None, "products")]).unwrap();
        assert_eq!(report.result, plain);
        let mut current = input;
        let mut saw_rewrite = false;
        for step in &report.steps {
            assert_eq!(step.before, current);
            if let Some(next) = step.replay().unwrap() {
                saw_rewrite = true;
                assert_eq!(step.method, "products");
                assert_eq!(step.rewrites()[0].position.as_ref(), [0]);
                current = next;
            } else {
                assert!(step.rewrites().is_empty());
            }
        }
        assert!(saw_rewrite);
        assert_eq!(current, report.result);
        assert!(
            report
                .steps
                .iter()
                .map(|s| s.elapsed)
                .sum::<std::time::Duration>()
                <= report.elapsed
        );
    }
}

use std::time::Duration;

use crate::{Ctx, NativeHost, Value, payload};
use bela_core::Context;

use crate::report_transport::{class, field, value};
use bela_result_traces::report::{Decision, Recorder, Rewrite};

#[test]
fn a_retained_steps_view_remains_indexable_after_the_report_is_released() {
    let c = Context::new();
    let ctx = Ctx::new(&c, &NativeHost);
    let x = c.symbol("x");
    let input = c.raw_add(vec![x.clone(), c.zero()]);
    let mut recorder = Recorder::new(input.clone(), 1);
    recorder.record(
        "example",
        "example.no-improvement",
        Duration::ZERO,
        Box::new([]),
        Decision::Rejected { size_after: 1 },
    );
    recorder.record(
        "example",
        "normalize.numbers",
        Duration::ZERO,
        Box::new([]),
        Decision::Accepted {
            after: x.clone(),
            size_after: 0,
            rewrites: Box::new([Rewrite {
                rule: "normalize.numbers",
                position: Box::new([]),
                bindings: Box::new([]),
                before: input,
                after: x.clone(),
                conditions: Box::new([]),
            }]),
            evidence: None,
        },
    );
    let report = value(recorder.finish(None));
    let steps = field(&ctx, &report, "steps").unwrap();
    drop(report);
    assert_eq!(payload::len(&ctx, &steps).unwrap().unwrap(), 2);
    let accepted = payload::item(&ctx, &steps, &Value::int(-1))
        .unwrap()
        .unwrap();
    assert_eq!(field(&ctx, &accepted, "after").unwrap().as_expr(), Some(&x));
    let rejected = payload::item(&ctx, &steps, &Value::int(0))
        .unwrap()
        .unwrap();
    assert!(field(&ctx, &rejected, "after").unwrap().is_none());
    assert_eq!(
        payload::len(&ctx, &field(&ctx, &rejected, "rewrites").unwrap())
            .unwrap()
            .unwrap(),
        0
    );
    let rewrites = field(&ctx, &accepted, "rewrites").unwrap();
    drop(steps);
    let rewrite = payload::item(&ctx, &rewrites, &Value::int(0))
        .unwrap()
        .unwrap();
    assert_eq!(class(&rewrite), Some("Rewrite"));
    assert_eq!(field(&ctx, &rewrite, "after").unwrap().as_expr(), Some(&x));
    assert!(
        payload::item(&ctx, &rewrites, &Value::int(1))
            .unwrap()
            .is_err()
    );
}

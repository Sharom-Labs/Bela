use bela_core::Context;

use super::{Decision, Recorder, Rewrite};
use std::time::{Duration, Instant};

#[test]
fn accepted_steps_connect_the_input_and_result_past_rejected_attempts() {
    let c = Context::new();
    let one = c.one();
    let input = c.raw_add(vec![c.zero(), one.clone()]);
    let mut recorder = Recorder::<()>::new(input.clone(), 1);
    recorder.record(
        "example",
        "example.unhelpful",
        Duration::ZERO,
        Box::new([]),
        Decision::Rejected { size_after: 2 },
    );
    let start = Instant::now();
    let after = c.add([one.clone(), c.zero()]).unwrap();
    let rewrite = Rewrite {
        rule: "normalize.numbers",
        position: Box::new([]),
        bindings: Box::new([]),
        before: input.clone(),
        after: after.clone(),
        conditions: Box::new([]),
    };
    recorder.record(
        "example",
        "normalize.numbers",
        start.elapsed(),
        Box::new([]),
        Decision::Accepted {
            after,
            size_after: 0,
            rewrites: Box::new([rewrite]),
            evidence: Some(()),
        },
    );
    let report = recorder.finish(None);
    let [rejected, accepted] = &*report.steps else {
        panic!("both attempts are visible");
    };
    assert_eq!(&rejected.before, &input);
    assert!(rejected.after().is_none());
    assert_eq!(rejected.size_after(), 2);
    assert!(rejected.rewrites().is_empty() && rejected.evidence().is_none());
    assert_eq!(&accepted.before, &input);
    assert_eq!(accepted.after(), Some(&one));
    assert_eq!(accepted.rewrites()[0].after, one);
    assert_eq!(report.result, one);
    assert!(rejected.elapsed + accepted.elapsed <= report.elapsed);
}

#[test]
fn local_replay_keeps_ancestor_normalization_explicit() {
    use bela_core::{Func, Node, order::sympy_args};

    let c = Context::new();
    let x = c.symbol("x");
    let input_term = c.intern(Node::Func(Func::Sin, Box::new([c.zero()])));
    let source = c.ordered_assoc(vec![input_term.clone(), x.clone()], Node::Add, 0);
    let local = Rewrite {
        rule: "trig.sin.zero",
        position: Box::new([0]),
        bindings: Box::new([("angle", c.zero())]),
        before: input_term,
        after: c.zero(),
        conditions: Box::new([]),
    };
    let raw = local.replay(&source).unwrap();
    assert_eq!(sympy_args(&raw), [c.zero(), x.clone()]);
    assert_ne!(raw, x);
    assert!(local.replay(&raw).is_err());
    let normalize = Rewrite {
        rule: "normalize.numbers",
        position: Box::new([]),
        bindings: Box::new([]),
        before: raw,
        after: x.clone(),
        conditions: Box::new([]),
    };
    let mut recorder = Recorder::<()>::new(source, 2);
    recorder.record(
        "test",
        "test.local",
        Duration::ZERO,
        Box::new([]),
        Decision::Accepted {
            after: x.clone(),
            size_after: 0,
            rewrites: Box::new([local, normalize]),
            evidence: None,
        },
    );
    assert_eq!(recorder.finish(None).steps[0].replay().unwrap(), Some(x));
}

#[test]
fn observed_traversal_replays_a_rule_followed_by_constructor_evaluation() {
    use bela_core::{Func, Node};

    use super::traversal::{LocalRewrite, replace_bottom_up};
    let c = Context::new();
    let input = c.intern(Node::Func(
        Func::Cos,
        Box::new([c.intern(Node::Func(Func::Sin, Box::new([c.zero()])))]),
    ));
    let (result, rewrites) = replace_bottom_up(&input, |node| {
        Ok(match node.node() {
            Node::Func(Func::Sin, args) if args[0] == c.zero() => Some(LocalRewrite {
                rule: "trig.sin.zero",
                replacement: c.zero(),
                bindings: Box::new([("angle", c.zero())]),
                conditions: Box::new([]),
            }),
            _ => None,
        })
    })
    .unwrap();
    let [local, normalize] = &*rewrites else {
        panic!("a local rule and its parent evaluation")
    };
    assert_eq!(local.position.as_ref(), [0]);
    assert_eq!(normalize.rule, "normalize.constructor");
    let mut replayed = input;
    for rewrite in &rewrites {
        replayed = rewrite.replay(&replayed).unwrap();
    }
    assert_eq!(result, c.one());
    assert_eq!(replayed, result);
}

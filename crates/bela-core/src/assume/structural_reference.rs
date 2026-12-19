//! Legacy structural FactKB/handler traversal, compiled only in tests.
use super::rules::PREREQ;
use super::*;
use std::cell::Cell;

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn active() -> bool {
    ACTIVE.get()
}

fn reference<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.set(self.0);
        }
    }
    let _scope = Restore(ACTIVE.replace(true));
    f()
}

pub(super) fn cold(e: &Expr, fact: Fact) -> Option<bool> {
    let trips = crate::recursion::trips();
    let kb = Kb(e.fact_cell());
    if kb.load() & SEEDED == 0 {
        retain_queried(e);
    }
    kb.seed(e);
    if let Some(v) = get(kb.load(), fact) {
        return v;
    }
    // Close an already-proven integer sum/product before trying numeric
    // sign prerequisites. No new queries are made here: a numerical pole
    // can otherwise give a sign inconsistent with its cached integer facts.
    if matches!(
        e.node(),
        crate::expr::Node::Add(_) | crate::expr::Node::Mul(_)
    ) && e.args().iter().all(|a| {
        matches!(a.as_number(), Some(crate::Number::Integer(_)))
            || get(a.fact_cell().load(Ordering::Acquire), Fact::Integer) == Some(Some(true))
    }) {
        kb.deduce(&[(Fact::Integer, true)]);
        if let Some(v) = kb.known(fact) {
            return Some(v);
        }
    }
    // Every prerequisite is queued at most once, so no heap worklist is needed.
    let mut to_check = [fact; NUM_FACTS];
    let mut len = 1;
    let mut queued = [false; NUM_FACTS];
    queued[fact as usize] = true;
    let mut i = 0;
    while i < len {
        let f = to_check[i];
        i += 1;
        if kb.contains(f) {
            continue;
        }
        let r = handlers::handler(e, f);
        if crate::recursion::trips() != trips
            || crate::build::deferred_error_pending()
            || crate::build::func::eval_error_pending()
        {
            // A query below failed: an unknown from an interrupted numerical
            // handler is not a learned fact and must not be cached.
            return None;
        }
        if let Some(Some(v)) = r {
            kb.deduce(&[(f, v)]);
        }
        if let Some(v) = kb.known(fact) {
            return Some(v);
        }
        for &g in PREREQ[f as usize] {
            if !queued[g as usize] {
                queued[g as usize] = true;
                to_check[len] = g;
                len += 1;
            }
        }
    }
    if let Some(v) = get(kb.load(), fact) {
        return v;
    }
    kb.tell(fact, None);
    None
}

fn corpus(c: &crate::Context) -> Vec<Expr> {
    use crate::{Func, Special};
    let x = c.symbol("x");
    let positive = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
    let nc = c.symbol_with("n", &[(Fact::Commutative, false)]).unwrap();
    let mut out: Vec<_> = Special::ALL.into_iter().map(|s| c.special(s)).collect();
    out.extend([-3, -1, 0, 1, 2, 7].map(|n| c.int(n)));
    out.extend([
        c.float(0.),
        c.float(1.25),
        x.clone(),
        positive.clone(),
        nc.clone(),
    ]);
    for fact in Fact::ALL {
        for value in [false, true] {
            if let Ok(e) =
                c.symbol_with(&format!("given_{}_{value}", fact.name()), &[(fact, value)])
            {
                out.push(e);
            }
        }
    }
    out.extend([
        c.tuple_([x.clone(), positive.clone()].to_vec()),
        c.raw_add(vec![x.clone(), c.int(2)]),
        c.raw_mul(vec![nc, positive.clone()]),
        c.raw_pow(&x, &c.int(-1)),
        c.func_unevaluated(Func::Abs, &[x]).unwrap(),
        c.func_unevaluated(Func::Log, &[positive]).unwrap(),
    ]);
    let leaves: Vec<_> = out.iter().filter(|e| matches!(e.node(),
        crate::Node::Number(_) | crate::Node::Symbol(_) | crate::Node::Special(_) if !matches!(e.node(), crate::Node::Special(crate::Special::True | crate::Special::False))
    )).cloned().collect();
    for seed in [1u64, 0xdeadbeef, 0x5eed1234, 0x2545f4914f6cdd1d] {
        let mut state = seed;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize
        };
        for _ in 0..24 {
            let left = leaves[next() % leaves.len()].clone();
            let right = leaves[next() % leaves.len()].clone();
            let e = match next() % 4 {
                0 => c.raw_add(vec![left, right]),
                1 => c.raw_mul(vec![left, right]),
                2 => c.raw_pow(&left, &c.int((next() % 5) as i64 - 2)),
                _ => c.func_unevaluated(Func::Abs, &[left]).unwrap(),
            };
            out.push(e);
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Answer(Option<bool>),
    Error(String),
    Panic,
}

fn observe(e: &Expr, f: Fact) -> Outcome {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ask(e, f)));
    let error = crate::take_deferred_error();
    match (result, error) {
        (Err(_), _) => Outcome::Panic,
        (Ok(_), Some(error)) => Outcome::Error(error.to_string()),
        (Ok(value), None) => Outcome::Answer(value),
    }
}

fn classify(reference: &Outcome, new: &Outcome) -> &'static str {
    use Outcome::*;
    match (reference, new) {
        (Panic, _) => "ReferencePanic",
        (_, Panic) => "CandidatePanic",
        (a, b) if a == b => "Agreement",
        (Error(_), Error(_)) => "ExceptionMismatch",
        (Error(_), _) => "ReferenceOnlyException",
        (_, Error(_)) => "CandidateOnlyException",
        (Answer(None), _) => "CandidateOnlyAnswer",
        (_, Answer(None)) => "CoverageGap",
        _ => "ConflictingDefinitives",
    }
}

#[test]
fn deterministic_structural_shadow() {
    let mut classes = std::collections::BTreeMap::new();
    let mut findings = Vec::new();
    for reverse in [false, true] {
        let (old_ctx, new_ctx) = (crate::Context::new(), crate::Context::new());
        let old = reference(|| corpus(&old_ctx));
        let new = corpus(&new_ctx);
        assert_eq!(old.len(), new.len());
        for repeat in [false, true] {
            for (case, (legacy, replacement)) in old.iter().zip(&new).enumerate() {
                for offset in 0..NUM_FACTS {
                    let f = Fact::ALL[if reverse {
                        NUM_FACTS - 1 - offset
                    } else {
                        offset
                    }];
                    let prior = reference(|| observe(legacy, f));
                    let next = observe(replacement, f);
                    let class = classify(&prior, &next);
                    *classes.entry(class).or_insert(0) += 1;
                    if class != "Agreement" {
                        findings.push((case, f, reverse, repeat, prior, next, class));
                    }
                }
            }
        }
        crate::clear_memos();
    }
    println!("structural shadow classifications: {classes:?}");
    assert!(findings.is_empty(), "unreviewed: {findings:#?}");
}

#[test]
fn recursion_abort_does_not_publish_unknown() {
    for legacy in [false, true] {
        let run = || {
            let c = crate::Context::new();
            let e = c.raw_add(vec![c.int(2), c.int(3)]);
            assert_eq!(
                crate::recursion::nested_n(crate::recursion::MAX_DEPTH, || ask(&e, Fact::Integer))
                    .unwrap(),
                None
            );
            assert!(crate::take_deferred_error().is_some());
            assert_eq!(ask(&e, Fact::Integer), Some(true));
            assert_eq!(ask(&e, Fact::Integer), Some(true));
        };
        if legacy { reference(run) } else { run() }
    }
}

#[test]
fn shared_node_queries_survive_parallel_reads_and_cache_clear() {
    use std::sync::Barrier;

    let run = |legacy| {
        let c = crate::Context::new();
        let expression = c.raw_add(vec![c.int(2), c.int(3)]);
        let start = Barrier::new(2);
        let query = |fact| {
            let work = || {
                start.wait();
                let values = (0..32).map(|_| ask(&expression, fact)).collect::<Vec<_>>();
                crate::clear_memos();
                assert_eq!(ask(&expression, fact), values[0]);
                values
            };
            if legacy { reference(work) } else { work() }
        };
        std::thread::scope(|scope| {
            let other = scope.spawn(|| query(Fact::Integer));
            let real = query(Fact::Real);
            let integer = other.join().unwrap();
            assert!(integer.iter().chain(&real).all(|v| *v == Some(true)));
            (integer, real)
        })
    };
    assert_eq!(run(false), run(true));
}

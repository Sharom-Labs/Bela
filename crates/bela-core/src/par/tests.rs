use super::*;
use crate::Context;

fn at<T>(n: usize, f: impl FnOnce() -> T) -> T {
    let prev = set_thread_override(Some(n));
    let r = f();
    set_thread_override(prev);
    r
}

#[test]
fn map_matches_serial_and_reaches_workers() {
    let c = Context::global();
    let x = c.symbol("x");
    let items: Vec<Expr> = (1..20)
        .map(|k| {
            c.pow(&c.add([x.clone(), c.int(k)]).unwrap(), &c.int(3))
                .unwrap()
        })
        .collect();
    let serial = at(1, || map_exprs(&items, |e| c.expand(e))).unwrap();
    let workers = std::sync::atomic::AtomicUsize::new(0);
    let par = at(4, || {
        map_exprs(&items, |e| {
            if in_worker() {
                workers.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            c.expand(e)
        })
    })
    .unwrap();
    assert_eq!(serial, par);
    assert_eq!(
        workers.load(std::sync::atomic::Ordering::Relaxed),
        items.len()
    );
}

#[test]
fn flags_reach_workers() {
    let c = Context::global();
    let x = c.symbol("x");
    let items: Vec<Expr> = (1..8).map(|k| c.int(k)).collect();
    let run = || {
        map_exprs(&items, |k| {
            c.mul([c.int(2), c.add([x.clone(), k.clone()])?])
        })
    };
    let on = crate::parameters::distribute();
    crate::parameters::set_distribute(false);
    let serial = at(1, run).unwrap();
    let par = at(4, run).unwrap();
    crate::parameters::set_distribute(on);
    assert_eq!(serial, par);
    assert_ne!(par, at(4, run).unwrap());
}

#[test]
fn the_allowance_and_the_caller_of_simplify_reach_workers() {
    let c = Context::global();
    let items: Vec<Expr> = (1..8).map(|k| c.int(k)).collect();
    let seen = || {
        map_exprs(&items, |_| {
            let user = crate::ext::simplify::for_user();
            Ok(c.int(2 * i64::from(bela_par::work::allowance()) + i64::from(user)))
        })
        .unwrap()
    };
    let inside = || crate::ext::simplify::for_engine(seen);
    let found = at(4, || bela_par::work::with_allowance(3, inside));
    assert!(found.iter().all(|e| *e == c.int(6)), "{found:?}");
    assert!(at(4, seen).iter().all(|e| *e == c.int(3)));
}

#[test]
fn a_serial_rerun_never_reissues_another_threads_dummy() {
    // while a region runs, another thread numbers Dummies; the
    // region's serial rerun must not number its own Dummies the same.
    let c = Context::global();
    let items: Vec<Expr> = (0..6).map(|k| c.int(k)).collect();
    let others = std::sync::Mutex::new(Vec::new());
    let make = |_: &Expr| {
        if in_worker() {
            let other = std::thread::spawn(|| Context::global().dummy(None, &[], None))
                .join()
                .unwrap()?;
            others.lock().unwrap().push(other);
        }
        c.dummy(None, &[], None)
    };
    let rerun = at(4, || map_exprs(&items, make)).unwrap();
    let others = others.into_inner().unwrap();
    assert_eq!(others.len(), items.len());
    let mut all: Vec<&Expr> = rerun.iter().chain(&others).collect();
    let n = all.len();
    all.sort_by_key(|d| d.to_string());
    all.dedup();
    assert_eq!(all.len(), n, "a Dummy was issued twice");
}

#[test]
fn a_new_dummy_reruns_serially() {
    let c = Context::global();
    let items: Vec<Expr> = (0..6).map(|k| c.int(k)).collect();
    let make = |_: &Expr| c.dummy(Some("d"), &[], None);
    let n = items.len() as u64;
    // The Dummy counter is process-wide and other tests in this binary number
    // Dummies concurrently. Compare only attempts in which no other thread
    // took a number: the count then moved by exactly one per item in each run.
    for _ in 0..100 {
        let start = crate::expr::dummy_count();
        let serial = at(1, || map_exprs(&items, make)).unwrap();
        if crate::expr::dummy_count() != start + n {
            continue;
        }
        crate::expr::set_dummy_count(start);
        let par = at(4, || map_exprs(&items, make)).unwrap();
        if crate::expr::dummy_count() != start + n {
            continue;
        }
        assert_eq!(serial, par);
        return;
    }
    panic!(
        "no attempt kept a clean Dummy count: other threads kept numbering Dummies, or the parallel region reissued numbers"
    );
}

#[test]
fn independent_results_commit_dummy_allocations_only_in_order() {
    let c = Context::global();
    let start = crate::expr::dummy_count();
    let items = [0, 1, 2, 3];
    let candidates = at(2, || {
        try_map_independent(&items, |&i| {
            assert!(in_worker());
            let dummy = c.dummy(Some("batch_trial"), &[], None).unwrap();
            match i {
                1 => Some(dummy), // Would expose a speculative number.
                2 => {
                    crate::build::defer_error(crate::Error::Runtime("trial error".into()));
                    Some(c.int(i))
                }
                _ => Some(c.int(i)),
            }
        })
    })
    .unwrap();
    let [first, fresh, pending, skipped] = candidates.try_into().ok().unwrap();
    assert!(fresh.is_none());
    assert!(pending.is_none());
    assert!(skipped.is_some());
    assert_eq!(crate::expr::dummy_count(), start);
    assert_eq!(first.unwrap().accept(), c.zero());
    assert_eq!(crate::expr::dummy_count(), start + 1);
}

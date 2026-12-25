use super::*;
use crate::assume::Fact;
use std::rc::Rc;
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

// Four disjoint siblings of this degree clear both size gates; the
// tests below also exercise smaller and shared-symbol siblings.
fn phase(c: &Context, n: usize, degree: usize, shared: bool) -> Expr {
    let terms = (0..n)
        .map(|j| {
            let x = c
                .symbol_with(
                    &format!("phase_z{}", if shared { 0 } else { j }),
                    &[(Fact::Positive, true)],
                )
                .unwrap();
            let p = c.add_(
                (0..=degree)
                    .map(|k| {
                        c.mul_(vec![
                            c.int((k + j + 1) as i64),
                            c.pow_(&x, &c.int(k as i64)),
                        ])
                    })
                    .collect(),
            );
            let g = c.add_((0..5).map(|k| c.pow_(&x, &c.int(k))).collect());
            let num = c.expand(&c.mul_(vec![p, g.clone()])).unwrap();
            let den = c
                .expand(&c.mul_(vec![c.add_(vec![x, c.int((j + 2) as i64)]), g]))
                .unwrap();
            c.func_(Func::Atan, vec![c.div_(&num, &den)])
        })
        .collect();
    c.add_(terms)
}

struct Threads(Option<usize>);
impl Threads {
    fn new(n: usize) -> Self {
        Self(bela_core::par::set_thread_override(Some(n)))
    }
}
impl Drop for Threads {
    fn drop(&mut self) {
        bela_core::par::set_thread_override(self.0);
    }
}

#[test]
fn subexpr_serial_identity_units_and_caller_memos() {
    let _serial = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::test_support::install_subsystems();
    let c = Context::new();
    let e = phase(&c, 4, 8, false);
    for units in [false, true] {
        let run = || {
            for opts in [
                SimplifyOpts::default(),
                SimplifyOpts {
                    ratio: None,
                    doit: false,
                    rational: Some(true),
                    ..Default::default()
                },
            ] {
                crate::build::clear_memos();
                let dummies = crate::expr::dummy_count();
                let serial = {
                    let _threads = Threads::new(1);
                    assert!(deep_args(&c, &e, opts).unwrap().is_none());
                    c.simplify(&e, opts).unwrap()
                };
                let serial_dummies = crate::expr::dummy_count() - dummies;
                let serial_memo = SIMPLIFY.with(|memo| {
                    memo.borrow()
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone().unwrap()))
                        .collect::<std::collections::HashMap<_, _>>()
                });
                crate::build::clear_memos();
                let _threads = Threads::new(2);
                let before = bela_core::par::regions_run();
                let dummies = crate::expr::dummy_count();
                let parallel = c.simplify(&e, opts).unwrap();
                assert_eq!(serial, parallel);
                let parallel_memo = SIMPLIFY.with(|memo| {
                    memo.borrow()
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone().unwrap()))
                        .collect::<std::collections::HashMap<_, _>>()
                });
                assert!(
                    serial_memo == parallel_memo,
                    "caller simplify memo contents changed"
                );
                assert!(
                    bela_core::par::regions_run() > before,
                    "expected actual sibling region"
                );
                assert_eq!(crate::expr::dummy_count() - dummies, serial_dummies);
                for term in sympy_args(&e) {
                    let before = SIMPLIFY_RUNS.get();
                    c.simplify(&term.args()[0], opts).unwrap();
                    assert_eq!(SIMPLIFY_RUNS.get(), before, "caller argument memo was lost");
                }
                let before = bela_core::par::regions_run();
                assert_eq!(c.simplify(&e, opts).unwrap(), serial);
                assert_eq!(
                    bela_core::par::regions_run(),
                    before,
                    "warm call should not re-evaluate"
                );
            }
        };
        if units {
            crate::settings::with_quantity_simplifier(
                Rc::new(|_| panic!("units unreachable on algebraic arguments")),
                run,
            );
            assert!(quantity_simplifier().is_none());
        } else {
            run();
        }
    }
}

#[test]
fn subexpr_small_shared_nested_and_host_hooks_decline() {
    let _serial = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::test_support::install_subsystems();
    let c = Context::new();
    let _threads = Threads::new(2);
    let opts = SimplifyOpts::default();
    let small = c.add_(
        (0..4)
            .map(|j| {
                c.func_(
                    Func::Atan,
                    vec![c.add_(vec![c.symbol(&format!("small_z{j}")), c.int(j)])],
                )
            })
            .collect(),
    );
    for e in [phase(&c, 3, 8, false), small, phase(&c, 4, 8, true)] {
        let before = bela_core::par::regions_run();
        assert!(deep_args(&c, &e, opts).unwrap().is_none());
        assert_eq!(bela_core::par::regions_run(), before);
    }
    let e = phase(&c, 4, 8, false);
    let key = (
        Setting::of(&c),
        sympy_args(&e)[0].args()[0].clone(),
        options_key(opts, false),
    );
    SIMPLIFY.with(|memo| {
        memo.borrow_mut()
            .insert(key, Err(Error::Unsupported("known failure".into())));
    });
    let before = bela_core::par::regions_run();
    assert!(deep_args(&c, &e, opts).unwrap().is_none());
    assert_eq!(bela_core::par::regions_run(), before);
    crate::build::clear_memos();
    let nested = c.add_(
        sympy_args(&e)
            .into_iter()
            .map(|node| {
                c.func_(
                    Func::Atan,
                    vec![c.func_(Func::Log, vec![node.args()[0].clone()])],
                )
            })
            .collect(),
    );
    assert!(deep_args(&c, &nested, opts).unwrap().is_none());
    let logs = c.add_(
        sympy_args(&e)
            .into_iter()
            .map(|node| c.func_(Func::Log, vec![node.args()[0].clone()]))
            .collect(),
    );
    let before = bela_core::par::regions_run();
    assert!(deep_args(&c, &logs, opts).unwrap().is_none());
    assert_eq!(bela_core::par::regions_run(), before);
    struct HostHook;
    impl bela_core::function::FunctionDef for HostHook {
        fn is_pure(&self) -> bool {
            true
        }
    }
    let head =
        bela_core::function::FunctionHead::new("subexpr_host", None, &[], Box::new(HostHook))
            .unwrap();
    let host = c.add_(
        sympy_args(&e)
            .into_iter()
            .map(|node| {
                c.apply_unevaluated(&head, &[node.args()[0].clone()])
                    .unwrap()
            })
            .collect(),
    );
    assert!(host.needs_host());
    assert!(deep_args(&c, &host, opts).unwrap().is_none());
    let thread = std::thread::current().id();
    crate::settings::with_simplify_measure(
        Rc::new(move |_| {
            assert_eq!(std::thread::current().id(), thread);
            1.0
        }),
        || {
            assert!(deep_args(&c, &e, opts).unwrap().is_none());
        },
    );
    crate::settings::with_ratio_error(Some("ratio error".into()), || {
        assert!(deep_args(&c, &e, opts).unwrap().is_none());
    });
    let callback: crate::settings::QuantitySimplifier = Rc::new(|e| e.clone());
    crate::settings::with_quantity_simplifier(callback.clone(), || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::settings::without_unreachable_quantity_hook(|| panic!("restore units"));
        }));
        assert!(Rc::ptr_eq(&callback, &quantity_simplifier().unwrap()));
    });
}

#[test]
fn subexpr_ephemeral_dummy_requests_serial_replay() {
    let _serial = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::test_support::install_subsystems();
    static OWNER: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);
    struct Inject(bool);
    impl bela_core::par::Captured for Inject {
        fn install(&self) -> Box<dyn std::any::Any> {
            if self.0 {
                // Nothing returned by the task contains this fresh Dummy.
                drop(
                    Context::global()
                        .dummy(Some("subexpr_ephemeral"), &[], None)
                        .unwrap(),
                );
            }
            Box::new(())
        }
    }
    fn capture() -> Option<Box<dyn bela_core::par::Captured>> {
        Some(Box::new(Inject(
            *OWNER.lock().unwrap() == Some(std::thread::current().id()),
        )))
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_core::par::register_runtime_state("subexpr-test-ephemeral", capture, || {})
    });
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            *OWNER.lock().unwrap() = None;
        }
    }
    let c = Context::new();
    let e = phase(&c, 4, 8, false);
    crate::build::clear_memos();
    let _threads = Threads::new(2);
    *OWNER.lock().unwrap() = Some(std::thread::current().id());
    let _restore = Restore;
    let dummies = crate::expr::dummy_count();
    let before = bela_core::par::regions_run();
    assert!(
        deep_args(&c, &e, SimplifyOpts::default())
            .unwrap()
            .is_none()
    );
    assert!(bela_core::par::regions_run() > before);
    assert_eq!(crate::expr::dummy_count(), dummies);
    assert!(SIMPLIFY.with(|memo| memo.borrow().is_empty()));
}

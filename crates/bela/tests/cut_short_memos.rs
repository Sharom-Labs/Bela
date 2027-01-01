//! A computation that an interrupt (Ctrl-C) or a work budget cut short
//! leaves nothing in a memo that a later call can hit (T0715): after an
//! interrupted or budgeted call, the same call without either returns what
//! it returns on a fresh cache.
//!
//! The property is checked over several memoized operations, with the
//! interrupt raised at each of the operation's first interrupt checks in
//! turn, and with work budgets from none to more than the operation uses.

// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

use std::cell::Cell;

use bela::Context;
use bela_core::interrupt;
use bela_native::{Ctx, NativeHost, Value, bind::run_op};

thread_local! {
    /// The interrupt checks left before the simulated Ctrl-C (`None`: none
    /// pending). It fires once, as a signal handler raises once.
    static INTERRUPT_IN: Cell<Option<u32>> = const { Cell::new(None) };
}

fn host_signal_check() -> bela_core::Result<()> {
    INTERRUPT_IN.with(|left| match left.get() {
        Some(0) => {
            left.set(None);
            Err(bela_core::Error::Runtime("KeyboardInterrupt".into()))
        }
        Some(n) => {
            left.set(Some(n - 1));
            Ok(())
        }
        None => Ok(()),
    })
}

/// Operations with a memo on their path, and inputs that reach interrupt
/// and work checkpoints.
const CASES: &[(&str, &[&str])] = &[
    ("simplify", &["1/(sqrt(2) + sqrt(3) + sqrt(5))"]),
    (
        "simplify",
        &["(x**3 + 3*x**2 + 3*x + 1)/(x**2 + 2*x + 1) + sin(x)**2 + cos(x)**2"],
    ),
    ("factor", &["x**12 - 1"]),
    ("solve", &["x**3 - 6*x**2 + 11*x - 6", "x"]),
    ("dsolve", &["Derivative(f(x), x, 2) + f(x)", "f(x)"]),
    ("series", &["exp(sin(x))", "x"]),
    ("limit", &["(exp(x) - 1 - x)/x**2", "x", "0"]),
    ("fu", &["sin(x)**2*cos(x)**3 + tan(x)*cos(x) - cos(3*x)"]),
    ("trigsimp", &["sin(x)**4 - cos(y)**4*tan(x) + cos(x)**4"]),
];

fn run(c: &Context, name: &str, args: &[&str]) -> String {
    let args = args
        .iter()
        .map(|a| Value::Expr(bela::parse(c, a).expect("test input parses")))
        .collect();
    let op = bela_native::find(name).expect("operation exists");
    match run_op(&Ctx::new(c, &NativeHost), op, args, vec![]) {
        Ok(v) => render(&v),
        Err(e) => format!("error: {e:?}"),
    }
}

fn render(v: &Value) -> String {
    match v {
        Value::Expr(e) => e.to_string(),
        Value::List(items) | Value::Tuple(items) => {
            let items: Vec<String> = items.iter().map(render).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Dict(items) => {
            let items: Vec<String> = items
                .iter()
                .map(|(k, v)| format!("{}: {}", render(k), render(v)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
        other => format!("{other:?}"),
    }
}

fn clear_caches(c: &Context) {
    let op = bela_native::find("clear_cache").expect("clear_cache exists");
    run_op(&Ctx::new(c, &NativeHost), op, vec![], vec![]).expect("clear_cache runs");
}

/// The interrupt checks `name(args)` makes on a fresh cache.
fn interrupt_checks(c: &Context, name: &str, args: &[&str]) -> u32 {
    clear_caches(c);
    INTERRUPT_IN.set(Some(u32::MAX));
    run(c, name, args);
    let left = INTERRUPT_IN.replace(None).expect("never fires");
    u32::MAX - left
}

#[test]
fn an_interrupted_call_leaves_no_memo_entry() {
    interrupt::install(host_signal_check);
    let c = Context::new();
    let mut failures = vec![];
    for &(name, args) in CASES {
        clear_caches(&c);
        let reference = run(&c, name, args);
        let checks = interrupt_checks(&c, name, args);
        if checks == 0 {
            failures.push(format!("{name}{args:?} reaches no interrupt check"));
        }
        // Each of the first checks, then a spread over the rest.
        let points = (0..checks.min(12)).chain((12..checks).step_by(1 + checks as usize / 12));
        for at in points {
            clear_caches(&c);
            INTERRUPT_IN.set(Some(at));
            run(&c, name, args);
            assert_eq!(INTERRUPT_IN.replace(None), None, "interrupt at {at} fired");
            let again = run(&c, name, args);
            if again != reference {
                failures.push(format!(
                    "{name}{args:?} after an interrupt at check {at} of {checks}: \
                     {again} instead of {reference}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_nested_computation_cannot_consume_the_callers_interrupt() {
    interrupt::install(host_signal_check);
    let expected = bela_core::Error::Runtime("KeyboardInterrupt".into());
    INTERRUPT_IN.set(Some(0));
    let (next_check, outer) = interrupt::with_host_error(|| {
        let (check, inner) = interrupt::with_host_error(interrupt::check);
        assert_eq!(check, Err(expected.clone()));
        assert_eq!(inner, Some(expected.clone()));
        // A nested algorithm can catch the error while choosing a fallback.
        // The caller must still stop instead of entering that fallback.
        interrupt::check()
    });
    assert_eq!(next_check, Err(expected.clone()));
    assert_eq!(outer, Some(expected));
    assert_eq!(interrupt::check(), Ok(()));
}

#[test]
fn an_interrupt_that_unwinds_through_a_nested_computation_is_reported() {
    interrupt::install(host_signal_check);
    let expected = bela_core::Error::Runtime("KeyboardInterrupt".into());
    INTERRUPT_IN.set(Some(0));
    let result = interrupt::stoppable(|| {
        interrupt::with_host_error(|| {
            let _ = interrupt::check();
            // A long step of arithmetic, which has no way to fail.
            bela_par::work::leave_if_stopped();
        })
    });
    assert_eq!(result.map(|_| ()), Err(expected));
}

#[test]
fn a_budgeted_call_leaves_no_memo_entry() {
    let c = Context::new();
    let mut failures = vec![];
    for &(name, args) in CASES {
        clear_caches(&c);
        let reference = run(&c, name, args);
        let mut cut = false;
        for budget in [
            0, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1597,
        ] {
            clear_caches(&c);
            let (_, exhausted) = interrupt::with_work_limit(budget, || run(&c, name, args));
            cut |= exhausted;
            let again = run(&c, name, args);
            if again != reference {
                failures.push(format!(
                    "{name}{args:?} after a work budget of {budget}: {again} instead of {reference}"
                ));
            }
        }
        if !cut {
            failures.push(format!("no budget cut {name}{args:?} short"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// What stands in for a value after an interrupt can make a later step panic.
#[test]
fn a_panic_after_an_interrupt_is_the_interrupt() {
    interrupt::install(host_signal_check);
    let expected = bela_core::Error::Runtime("KeyboardInterrupt".into());
    let interrupted = || {
        INTERRUPT_IN.set(Some(0));
        let _ = interrupt::check();
        assert!(!interrupt::cut_short(), "a stand-in");
    };
    assert_eq!(interrupt::watched(interrupted), Err(expected.clone()));
    assert_eq!(interrupt::stoppable(interrupted), Err(expected));
    assert_eq!(interrupt::check(), Ok(()));
    let fault = std::panic::catch_unwind(|| interrupt::watched(|| panic!("a fault")));
    assert!(fault.is_err());
}
